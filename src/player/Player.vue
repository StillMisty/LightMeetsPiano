<script setup lang="ts">
import "./glass.css";
import { computed, onMounted, ref, shallowRef } from "vue";
import {
  FolderOpen,
  Play,
  Pause,
  Minus,
  X,
  Minimize2,
  Maximize2,
  Repeat1,
  Repeat,
  ChevronLeft,
  Info,
  Pin,
  PinOff,
} from "@lucide/vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  getCurrentWindow,
  LogicalSize,
  PhysicalPosition,
  currentMonitor,
} from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { decodeFile, time, type Score } from "./score";
const native = isTauri(),
  win = native ? getCurrentWindow() : null;
const sheet = shallowRef<Score>(),
  fileInput = ref<HTMLInputElement>(),
  mini = ref(false),
  pinned = ref(true);
const playing = ref(false),
  repeat = ref(false),
  drag = ref(false),
  pos = ref(0),
  speed = ref(1),
  toast = ref(""),
  detail = ref(false);
const d = computed(() => sheet.value?.duration || 1);
const sent = ref(0);
let timer = 0,
  gen = 0,
  base = 0,
  epoch = 0,
  loading = 0;
let queue = Promise.resolve();
function notify(s: string) {
  toast.value = s;
  clearTimeout(timer);
  timer = window.setTimeout(() => (toast.value = ""), 2600);
}
function command(cb: () => Promise<void>) {
  queue = queue.then(cb).catch((e) => {
    playing.value = false;
    notify(String(e));
  });
  return queue;
}
function pause() {
  gen++;
  if (native && playing.value) void command(() => invoke("silence"));
  playing.value = false;
}
const picking = ref(false);
async function chooseScore() {
  if (picking.value) return;
  pause();
  if (!native) {
    fileInput.value?.click();
    return;
  }
  picking.value = true;
  toast.value = "";
  try {
    await queue;
    const bytes = await invoke<ArrayBuffer>("select_score");
    // A zero-length native response is a user cancellation.
    if (bytes.byteLength > 0) await load(new File([bytes], "score.txt"));
  } catch (e) {
    notify(typeof e === "string" ? e : "无法打开琴谱，请重新选择");
  } finally {
    picking.value = false;
  }
}
async function load(file?: File) {
  drag.value = false;
  if (!file) return;
  const ticket = ++loading;
  pause();
  try {
    const parsed = await decodeFile(file);
    if (ticket !== loading) return;
    pause();
    sheet.value = parsed;
    sent.value = 0;
    pos.value = 0;
    detail.value = false;
    toast.value = "";
  } catch (e) {
    notify(
      e instanceof SyntaxError
        ? "无法读取，请选择 SkyStudio TXT"
        : String((e as Error).message),
    );
  }
}
function start() {
  if (!sheet.value) {
    void chooseScore();
    return;
  }
  if (pos.value >= d.value - 1) pos.value = 0;
  if (!native) return notify("请在 Windows 桌面程序中弹奏");
  const id = ++gen,
    track = sheet.value;
  base = pos.value;
  playing.value = true;
  toast.value = "";
  epoch = Infinity;
  sent.value = 0;
  void command(async () => {
    if (id !== gen) return;
    try {
      await invoke("perform", {
        id,
        notes: track.notes,
        start: Math.floor(base),
        duration: d.value,
        speed: speed.value,
      });
    } catch (e) {
      if (id === gen) {
        playing.value = false;
        notify(String(e));
      }
    }
  });
}
function toggle() {
  if (picking.value) return;
  if (playing.value) pause();
  else start();
}
function finish() {
  pause();
  pos.value = 0;
  if (repeat.value) start();
}
function seek(t: number) {
  const was = playing.value;
  pause();
  pos.value = Math.max(0, Math.min(d.value, t));
  if (was && pos.value < d.value) start();
}
function changeSpeed() {
  const was = playing.value;
  pause();
  const v = [0.5, 0.75, 1, 1.25, 1.5];
  speed.value = v[(v.indexOf(speed.value) + 1) % v.length];
  if (was) start();
}
function draw() {
  if (!playing.value) return;
  if (Number.isFinite(epoch))
    pos.value = Math.min(
      d.value,
      base + Math.min(150, performance.now() - epoch) * speed.value,
    );
}
setInterval(draw, 32);
onMounted(async () => {
  if (native) {
    await listen<{ id: number; ms: number; reason: string; sent: number }>(
      "transport",
      ({ payload: e }) => {
        if (e.id !== gen) return;
        sent.value = e.sent;
        if (e.reason === "waiting") {
          notify("请在 5 秒内切回光遇并松开组合键");
          return;
        }
        if (e.reason === "play" && epoch === Infinity) toast.value = "";
        base = e.ms;
        pos.value = base;
        epoch = performance.now();
        if (e.reason === "end") finish();
        else if (e.reason === "blocked") {
          pause();
          notify("Windows 拒绝发送按键，已暂停");
        } else if (e.reason === "focus") {
          pause();
          notify("请切回光遇并松开组合键后再播放");
        }
      },
    );
    await listen("toggle-play", () => {
      if (sheet.value) toggle();
    });
    await listen("halt", () => {
      pause();
      pos.value = 0;
    });
  }
  window.addEventListener("keydown", (e) => {
    if (e.repeat || picking.value || e.altKey) return;
    if (e.ctrlKey && e.code === "KeyO") {
      e.preventDefault();
      void chooseScore();
      return;
    }
    if (e.ctrlKey) return;
    if (e.key === "Escape") {
      if (detail.value) detail.value = false;
      else pause();
    }
    if (e.code === "Space") {
      e.preventDefault();
      toggle();
    }
    if (sheet.value && e.key === "ArrowLeft") seek(pos.value - 5000);
    if (sheet.value && e.key === "ArrowRight") seek(pos.value + 5000);
  });
});
async function collapse() {
  const next = !mini.value;
  detail.value = false;
  if (win) {
    await win.setSize(new LogicalSize(next ? 196 : 300, next ? 44 : 180));
    mini.value = next;
    const m = await currentMonitor();
    if (m) {
      const p = await win.outerPosition(),
        sz = await win.outerSize(),
        a = m.workArea;
      await win.setPosition(
        new PhysicalPosition(
          Math.max(
            a.position.x,
            Math.min(p.x, a.position.x + a.size.width - sz.width),
          ),
          Math.max(
            a.position.y,
            Math.min(p.y, a.position.y + a.size.height - sz.height),
          ),
        ),
      );
    }
  } else mini.value = next;
}
async function hide() {
  if (win) await win.hide();
}
async function close() {
  pause();
  await queue;
  await win?.close();
}
async function pin() {
  await win?.setAlwaysOnTop(!pinned.value);
  pinned.value = !pinned.value;
}
const hint = ref(-1),
  scrub = ref(false);
let resume = false;
function at(e: PointerEvent) {
  const rect = (e.currentTarget as Element).getBoundingClientRect();
  return (
    Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)) * d.value
  );
}
function pointer(e: PointerEvent) {
  hint.value = at(e);
  if (e.type === "pointerdown") {
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    scrub.value = true;
    resume = playing.value;
    pause();
  }
  if (scrub.value) pos.value = hint.value;
  if (scrub.value && (e.type === "pointerup" || e.type === "pointercancel")) {
    scrub.value = false;
    hint.value = -1;
    if (resume && e.type === "pointerup" && pos.value < d.value) start();
    resume = false;
  }
}
</script>
<template>
  <main
    :class="{ mini, drag }"
    @dragover.prevent="drag = true"
    @dragleave.prevent="drag = false"
    @drop.prevent="load($event.dataTransfer?.files[0])"
    @contextmenu.prevent
  >
    <input
      v-if="!native"
      ref="fileInput"
      type="file"
      hidden
      accept=".txt,.json"
      @change="
        load(($event.target as HTMLInputElement).files?.[0]);
        ($event.target as HTMLInputElement).value = '';
      "
    />
    <header data-tauri-drag-region>
      <button
        v-if="!mini"
        @click="detail = !detail"
        :title="detail ? '返回' : '曲目信息及快捷键'"
      >
        <ChevronLeft v-if="detail" /><Info v-else />
      </button>
      <template v-if="sheet && !mini && !detail">
        <button class="speed" @click="changeSpeed" title="切换倍速">
          {{ speed }}×
        </button>
        <button
          @click="repeat = !repeat"
          :class="{ selected: repeat }"
          :title="repeat ? '取消单曲循环' : '单曲循环'"
        >
          <Repeat1 v-if="repeat" /><Repeat v-else />
        </button>
      </template>
      <div class="name" data-tauri-drag-region>
        <b v-if="mini">{{ sheet?.title }}</b>
        <b v-else-if="detail">曲目信息及快捷键</b>
        <b v-else-if="!sheet">LightMeetsPiano</b>
      </div>
      <button v-if="!mini" @click="pin" :title="pinned ? '取消置顶' : '置顶'">
        <Pin v-if="pinned" class="inkfill" /><PinOff v-else />
      </button>
      <button
        v-if="sheet"
        class="fold"
        @click="collapse"
        :title="mini ? '展开' : '收成窄条'"
      >
        <Maximize2 v-if="mini" /><Minimize2 v-else />
      </button>
      <button @click="hide" title="隐藏到托盘 · Ctrl + Alt + H">
        <Minus />
      </button>
      <button v-if="!mini" @click="close" title="退出"><X /></button>
    </header>
    <section v-if="detail" class="info">
      <strong>{{ sheet?.title || "LightMeetsPiano" }}</strong>
      <div v-if="sheet">本次已发送 {{ sent }} 次按键</div>
      <div v-else>拖动标题移动窗口</div>
      <div>打开琴谱 <kbd>Ctrl + O</kbd></div>
      <div>隐藏 / 唤回 <kbd>Ctrl + Alt + H</kbd></div>
      <div>播放 / 暂停 <kbd>Ctrl + Alt + P</kbd></div>
    </section>
    <section v-else-if="!sheet" class="empty">
      <button
        class="import"
        title="打开琴谱 · Ctrl + O"
        @click="chooseScore"
        :disabled="picking"
      >
        <FolderOpen />打开琴谱
      </button>
      <span>拖入 TXT / JSON 琴谱，或按 Ctrl + O</span>
    </section>
    <template v-else>
      <section class="controls">
        <div v-if="!mini" class="track">
          <strong :title="sheet.title">{{ sheet.title }}</strong>
          <span :title="sheet.author">作者　{{ sheet.author }}</span>
          <span :title="sheet.transcribedBy"
            >谱者　{{ sheet.transcribedBy }}</span
          >
        </div>
        <button
          v-if="!mini"
          @click="chooseScore"
          :disabled="picking"
          title="更换琴谱 · Ctrl + O"
        >
          <FolderOpen /> 换谱
        </button>
        <button
          class="play"
          @click="toggle"
          :title="(playing ? '暂停' : '游戏弹奏') + ' · Ctrl + Alt + P'"
        >
          <Pause v-if="playing" /><Play v-else />
          <span v-if="!mini">{{ playing ? "暂停" : "弹奏" }}</span>
        </button>
      </section>
      <div class="progress">
        <span v-if="!mini">{{ time(hint < 0 ? pos : hint) }}</span>
        <div
          class="timeline"
          role="slider"
          tabindex="0"
          aria-label="曲谱进度"
          :aria-valuenow="Math.round(pos)"
          :aria-valuetext="time(pos)"
          title="拖动调整进度"
          @keydown.home.prevent="seek(0)"
          @keydown.end.prevent="seek(d)"
          :aria-valuemax="d"
          aria-valuemin="0"
          @pointerdown.left="pointer"
          @pointermove="pointer"
          @pointerup.left="pointer"
          @pointercancel="pointer"
          @pointerleave="hint = -1"
        >
          <div class="rail">
            <div class="fill" :style="{ width: (pos / d) * 100 + '%' }"></div>
          </div>
        </div>
        <span v-if="!mini">{{ time(d) }}</span>
      </div>
    </template>
    <div v-if="toast" :title="toast" class="notice" role="status">
      {{ toast }}
    </div>
    <div v-if="drag" class="drop">松开以导入琴谱</div>
  </main>
</template>
