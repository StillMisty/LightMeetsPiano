<script setup lang="ts">
import { time, type Score } from "../player/score";
import {
  beginning,
  groupNotes,
  now,
  readClock,
  grid,
  type Transport,
  type Update,
  type Placement,
} from "./timeline";
import { Button } from "@/components/ui/button";
import {
  ChevronLeft,
  FolderOpen,
  ListMusic,
  Maximize2,
  Minimize2,
  Minus,
  Pause,
  Play,
  Repeat1,
  RotateCcw,
  X,
} from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, emitTo, type UnlistenFn } from "@tauri-apps/api/event";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

const props = defineProps<{
  score: Score;
  mini: boolean;
  busy: boolean;
  libraryOpen: boolean;
}>();
const emit = defineEmits<{
  exit: [reason?: string];
  choose: [];
  dropped: [file: File];
  library: [];
  collapse: [];
  hide: [];
  close: [];
}>();

const playing = ref(false),
  repeat = ref(false);
const speed = ref(1),
  pos = ref(beginning(props.score));
const duration = computed(() => props.score.duration);
const percent = computed(
  () => (Math.max(0, pos.value) * 100) / duration.value + "%",
);
const error = ref(""),
  status = ref("");
// Entering practice requests one visual start. A pause or app switch
// cancels that request even when we have not yet received a single frame.
const queued = ref(true);
const active = computed(() => playing.value || queued.value);
const playTitle = computed(() =>
  active.value ? "暂停" : pos.value >= duration.value ? "重练" : "开始跟练",
);
const listeners: UnlistenFn[] = [];
let clock: Transport,
  beats = groupNotes(props.score);
let interval = 0,
  late = 0,
  timer = 0,
  connectTimer = 0,
  scanTimer = 0;
let ready = false,
  disposed = false,
  resume = false;
let generation = 0,
  scanId = 0,
  misses = 0;
let placement: Placement | undefined;

function warn(msg: string) {
  error.value = msg;
  clearTimeout(timer);
  timer = window.setTimeout(() => (error.value = ""), 3600);
}
function send(extra: Partial<Update> = {}) {
  if (disposed || !ready) return;
  const update: Update = { clock, placement, hidden: !placement, ...extra };
  void emitTo("guide", "practice-state", update).catch(() => {
    if (!disposed) warn("跟练提示已断开");
  });
}
function resetClock(t: number, run: boolean, extra: Partial<Update> = {}) {
  pos.value = t;
  playing.value = run;
  clock = {
    at: now(),
    position: t,
    running: run,
    speed: speed.value,
    duration: duration.value,
    first: beginning(props.score),
    repeat: repeat.value,
  };
  send(extra);
}
function refresh() {
  if (!playing.value) return;
  pos.value = readClock(clock, now());
  if (pos.value >= duration.value) resetClock(duration.value, false);
}
function pause() {
  generation++;
  resume = false;
  queued.value = false;
  refresh();
  resetClock(pos.value, false);
}
function startIfLocated() {
  if (!ready || !placement || !queued.value || props.busy || disposed) return;
  queued.value = false;
  resetClock(
    pos.value >= duration.value ? beginning(props.score) : pos.value,
    true,
  );
}
async function toggle() {
  if (props.busy || props.libraryOpen || disposed) return;
  if (active.value) return pause();
  queued.value = true;
  if (!ready) return;
  const id = ++generation;
  try {
    await invoke("guide_focus");
    if (id !== generation || disposed) return;
    if (!placement) schedule(0);
    else startIfLocated();
  } catch (e) {
    if (id !== generation || disposed) return;
    pause();
    warn(String(e));
  }
}
defineExpose({ pause, toggle });

function schedule(delay: number) {
  clearTimeout(scanTimer);
  if (ready && !disposed) scanTimer = window.setTimeout(scan, delay);
}
function invalidate(keepPlaying: boolean) {
  scanId++;
  clearTimeout(scanTimer);
  placement = undefined;
  misses = 0;
  refresh();
  const playAfter = keepPlaying && active.value;
  pause();
  queued.value = playAfter;
}
function remeasure() {
  if (!ready || disposed) return;
  invalidate(true);
  schedule(0);
}
async function scan() {
  if (!ready || disposed) return;
  const id = ++scanId;
  let found: Placement | null = null;
  let message = "等待打开 15 键乐器";
  try {
    found = await invoke<Placement | null>("guide_detect");
  } catch (e) {
    message = String(e);
  }
  if (id !== scanId || disposed) return;
  if (found && grid({ hidden: false, placement: found }, 1, 1)) {
    misses = 0;
    status.value = "";
    const changed =
      !placement ||
      found.some(
        (v, k) => Math.abs(v - placement![k]) > (k < 4 ? 0.001 : 0.003),
      );
    if (changed) placement = found;
    if (queued.value && !props.busy) startIfLocated();
    else if (changed) send();
    schedule(950);
    return;
  }
  // A press can obscure a key for one frame. Confirm a miss quickly,
  // and never show a guessed grid while waiting for the instrument.
  misses++;
  if (misses >= 2) {
    if (placement) invalidate(true);
    status.value = message;
  }
  schedule(placement ? 115 : 310);
}
async function connect() {
  if (disposed) return;
  try {
    const opened = await invoke<boolean>("guide_open");
    if (disposed) return;
    if (!opened) {
      status.value = "等待打开光遇";
      connectTimer = window.setTimeout(connect, 750);
      return;
    }
    if (!ready)
      late = window.setTimeout(() => {
        if (!ready && !disposed) emit("exit", "未连接到提示层，请重试");
      }, 12000);
  } catch (e) {
    if (!disposed) emit("exit", String(e));
  }
}
function seek(ms: number) {
  resetClock(
    ms <= 0 ? beginning(props.score) : Math.min(ms, duration.value),
    playing.value && ms < duration.value,
  );
}
function beginSeek() {
  const was = active.value;
  pause();
  resume = was;
}
function endSeek() {
  if (resume && pos.value < duration.value) void toggle();
  resume = false;
}
function changeSpeed(v: number) {
  refresh();
  speed.value = v;
  resetClock(pos.value, playing.value);
}
function loop() {
  refresh();
  repeat.value = !repeat.value;
  resetClock(pos.value, playing.value);
}
watch(
  () => props.score,
  (next) => {
    pause();
    beats = groupNotes(next);
    error.value = "";
    resetClock(beginning(next), false, { beats });
  },
);
function shortcut(e: KeyboardEvent) {
  if (e.repeat || e.altKey || props.busy || props.libraryOpen) return;
  if (e.ctrlKey) return;
  if (e.key === "Escape") return pause();
  if (e.code === "Space" && !(e.target instanceof HTMLButtonElement)) {
    e.preventDefault();
    void toggle();
  }
  if (e.target instanceof HTMLInputElement) return;
  if (e.key === "ArrowLeft" || e.key === "ArrowRight")
    seek(pos.value + (e.key === "ArrowRight" ? 5000 : -5000));
  if (e.key === "Home") seek(0);
}
onMounted(async () => {
  window.addEventListener("keydown", shortcut);
  window.addEventListener("pointerup", endSeek);
  window.addEventListener("pointercancel", endSeek);
  interval = window.setInterval(refresh, 40);
  resetClock(pos.value, false);
  try {
    listeners.push(
      ...(await Promise.all([
        listen("practice-ready", () => {
          if (disposed) return;
          clearTimeout(late);
          ready = true;
          send({ beats });
          schedule(0);
        }),
        listen("guide-closed", () => {
          if (!disposed) emit("exit", "光遇窗口已关闭");
        }),
        listen("guide-blur", () => {
          if (disposed) return;
          invalidate(false);
          status.value = "等待返回光遇";
        }),
        listen("guide-visible", remeasure),
        listen("practice-resize", remeasure),
      ])),
    );
    if (disposed) {
      listeners.forEach((f) => f());
      return;
    }
    await connect();
  } catch (e) {
    if (!disposed) emit("exit", String(e));
  }
});
onBeforeUnmount(() => {
  disposed = true;
  scanId++;
  generation++;
  clearInterval(interval);
  for (const id of [connectTimer, scanTimer, late, timer]) clearTimeout(id);
  listeners.forEach((f) => f());
  window.removeEventListener("keydown", shortcut);
  window.removeEventListener("pointerup", endSeek);
  window.removeEventListener("pointercancel", endSeek);
});
</script>
<template>
  <main
    class="controller text-foreground relative flex h-screen w-screen flex-col select-none overflow-hidden"
    :class="{ compact: mini }"
    @dragover.prevent
    @drop.prevent="
      $event.dataTransfer?.files[0] &&
      emit('dropped', $event.dataTransfer.files[0])
    "
    @contextmenu.prevent
  >
    <div v-if="mini" class="flex h-full items-center gap-1">
      <div data-tauri-drag-region class="min-w-0 flex-1 px-1">
        <div class="truncate text-[11px] pointer-events-none" role="status">
          {{ status || score.title }}
        </div>
        <input
          type="range"
          class="narrow"
          aria-label="进度"
          :style="{ '--value': percent }"
          min="0"
          :max="duration"
          :value="Math.max(0, pos)"
          @pointerdown="beginSeek"
          @input="seek(+($event.target as HTMLInputElement).value)"
        />
      </div>
      <Button
        variant="ghost"
        size="icon-sm"
        :title="playTitle"
        :disabled="busy"
        @click="toggle"
      >
        <Pause v-if="active" fill="currentColor" /><Play
          v-else
          fill="currentColor"
        />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        title="展开"
        @click="emit('collapse')"
        ><Maximize2
      /></Button>
    </div>
    <template v-else>
      <header class="flex shrink-0 items-center" data-tauri-drag-region>
        <Button
          size="icon-sm"
          variant="ghost"
          title="退出跟练"
          @click="emit('exit')"
          ><ChevronLeft
        /></Button>
        <div class="pointer-events-none flex-1 min-w-0 pl-1">
          <h1 class="truncate text-[13px] font-semibold leading-5">
            {{ score.title }}
          </h1>
          <span
            class="block truncate text-[11px] leading-4 text-slate-300"
            role="status"
          >
            {{ status || "跟练" }}
          </span>
        </div>
        <Button
          size="icon-sm"
          variant="ghost"
          title="收成窄条"
          @click="emit('collapse')"
          ><Minimize2
        /></Button>
        <Button
          size="icon-sm"
          variant="ghost"
          title="隐藏控制条 · Ctrl + Alt + H"
          @click="emit('hide')"
          ><Minus
        /></Button>
        <Button
          size="icon-sm"
          variant="ghost"
          title="关闭播放器"
          @click="emit('close')"
          ><X
        /></Button>
      </header>
      <section class="flex flex-1 flex-col justify-evenly">
        <label class="scrub">
          <span>{{ time(Math.max(0, pos)) }}</span>
          <input
            aria-label="进度"
            min="0"
            :max="duration"
            :value="Math.max(0, pos)"
            type="range"
            :style="{ '--value': percent }"
            @pointerdown="beginSeek"
            @input="seek(+($event.target as HTMLInputElement).value)"
          />
          <span>{{ time(duration) }}</span>
        </label>
        <div class="scrub">
          <span>速度</span>
          <input
            aria-label="跟练速度"
            min="0.25"
            max="1.5"
            step="0.05"
            :value="speed"
            type="range"
            :style="{ '--value': (speed - 0.25) * 80 + '%' }"
            @input="changeSpeed(+($event.target as HTMLInputElement).value)"
          />
          <button class="rate" title="恢复原速" @click="changeSpeed(1)">
            {{ speed.toFixed(2) }}×
          </button>
        </div>
      </section>
      <footer class="flex shrink-0 items-center justify-between px-2">
        <Button
          size="icon"
          variant="ghost"
          title="更换琴谱 · Ctrl + O"
          :disabled="busy"
          @click="emit('choose')"
        >
          <FolderOpen />
        </Button>
        <Button
          size="icon"
          variant="ghost"
          title="歌单 · Ctrl + L"
          :disabled="busy"
          @click="emit('library')"
          ><ListMusic
        /></Button>
        <Button
          size="sm"
          variant="secondary"
          class="play"
          :disabled="busy"
          :title="playTitle + ' · Ctrl + Alt + P'"
          @click="toggle"
        >
          <Pause v-if="active" fill="currentColor" /><Play
            v-else
            fill="currentColor"
          />
          {{ active ? "暂停" : pos >= duration ? "重练" : "开始" }}
        </Button>
        <Button size="icon" variant="ghost" title="从头开始" @click="seek(0)"
          ><RotateCcw
        /></Button>
        <Button
          size="icon"
          variant="ghost"
          title="循环跟练"
          :aria-pressed="repeat"
          :class="{ 'bg-white/15': repeat }"
          @click="loop"
          ><Repeat1
        /></Button>
      </footer>
    </template>
    <p
      role="alert"
      v-if="error"
      class="bg-card/95 pointer-events-none absolute inset-x-1 bottom-1 rounded-lg p-1 text-center text-[11px]"
    >
      {{ error }}
    </p>
  </main>
</template>
<style scoped>
.controller {
  font-family:
    -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei UI",
    sans-serif;
  font-variant-numeric: tabular-nums;
  border: 1px solid rgb(222 234 255 / 16%);
  border-radius: 17px;
  background: rgb(11 18 33 / 73%);
  color: #f3f6fb;
  padding: 10px 7px 9px;
}
.compact {
  padding: 3px 5px;
  border-radius: 12px;
}
header button {
  width: 28px;
  color: #e4e9f2;
}
header button:first-child {
  width: 25px;
}
button {
  cursor: pointer;
  border-radius: 12px;
}
button:active {
  opacity: 0.65;
}
button.play {
  background-color: rgb(221 234 255 / 16%);
  height: 35px;
  width: 96px;
  font-weight: 500;
  border-radius: 18px;
  color: #f2f6ff;
  font-size: 13px;
}
button.play:hover {
  background-color: rgb(221 234 255 / 25%);
}
.scrub {
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr) 44px;
  align-items: center;
  gap: 7px;
  font-size: 11px;
  text-align: center;
  color: #dae2ef;
}
.rate {
  color: #eff5fc;
  padding: 4px 0;
  font-variant-numeric: tabular-nums;
}
input {
  appearance: none;
  background: transparent;
  width: 100%;
  min-width: 0;
  height: 26px;
  cursor: pointer;
  margin: 0;
  touch-action: none;
}
input::-webkit-slider-runnable-track {
  height: 4px;
  border-radius: 2px;
  background: linear-gradient(
    to right,
    #e1eaf6 var(--value),
    #bccce247 var(--value)
  );
}
input::-webkit-slider-thumb {
  appearance: none;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #eef3fa;
  margin-top: -4px;
}
input.narrow {
  height: 12px;
  display: block;
}
input.narrow::-webkit-slider-thumb {
  height: 9px;
  width: 9px;
  margin-top: -2.5px;
}
input:focus-visible,
.rate:focus-visible {
  outline: 1px solid #ccdcf7;
  outline-offset: 1px;
  border-radius: 4px;
}
</style>
