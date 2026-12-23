<script setup lang="ts">
import LibraryPanel from "./LibraryPanel.vue";
import {
  listScores,
  readScore,
  rememberScore,
  removeScore,
  type LibraryItem,
} from "./library";
import { decodeFile, time, type Score } from "./score";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import Practice from "@/practice/Practice.vue";
import {
  ChevronLeft,
  FolderOpen,
  Info,
  ListMusic,
  Maximize2,
  Minimize2,
  Minus,
  Pause,
  Piano,
  Pin,
  PinOff,
  Play,
  Repeat,
  Repeat1,
  X,
} from "@lucide/vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  currentMonitor,
  getCurrentWindow,
  LogicalSize,
  PhysicalPosition,
} from "@tauri-apps/api/window";
import { computed, nextTick, onMounted, ref, shallowRef } from "vue";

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
const practice = ref(false),
  switching = ref(false),
  practiceView = ref<{ pause: () => void; toggle: () => void }>();
const playerInactive = computed(() => practice.value || switching.value);
const libraryOpen = ref(false),
  entries = shallowRef<LibraryItem[]>([]),
  currentId = ref("");
let saving = Promise.resolve();
let timer = 0,
  gen = 0,
  base = 0,
  epoch = 0;
let queue = Promise.resolve();
let swallowToggle = false,
  swallowTimer = 0;
let dragDepth = 0,
  dragTimer = 0;

// dragleave also fires when the pointer crosses child elements, which used to
// make the drop overlay flicker. Track nesting and debounce the hide instead.
function onDragEnter(e: DragEvent) {
  if (!e.dataTransfer?.types.includes("Files")) return;
  dragDepth++;
  clearTimeout(dragTimer);
  drag.value = true;
}
function onDragLeave() {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth > 0) return;
  clearTimeout(dragTimer);
  dragTimer = window.setTimeout(() => {
    if (dragDepth === 0) drag.value = false;
  }, 120);
}
function onDrop(e: DragEvent) {
  dragDepth = 0;
  clearTimeout(dragTimer);
  drag.value = false;
  void load(e.dataTransfer?.files[0]);
}

// Clicking the player while it is playing makes this window take focus, so the
// transport pauses before the click lands. Swallow that one click instead of
// letting it restart the playback it just stopped.
function armSwallow() {
  swallowToggle = true;
  clearTimeout(swallowTimer);
  swallowTimer = window.setTimeout(() => (swallowToggle = false), 800);
}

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
async function pickFile() {
  const bytes = await invoke<ArrayBuffer>("select_score");
  // A zero-length native response is a user cancellation.
  return bytes.byteLength ? new File([bytes], "score.txt") : undefined;
}
async function chooseScore() {
  if (picking.value || switching.value) return;
  if (!native) {
    fileInput.value?.click();
    return;
  }
  await changeScore(async () => {
    await queue;
    const file = await pickFile();
    if (file) return decodeFile(file);
  });
}
function acceptScore(parsed: Score, id = "") {
  sheet.value = parsed;
  currentId.value = id;
  sent.value = 0;
  pos.value = 0;
  detail.value = false;
  toast.value = "";
}
function load(file?: File) {
  drag.value = false;
  if (!file) return;
  return changeScore(async () => {
    if (!/\.(txt|json)$/i.test(file.name))
      throw Error("请选择 TXT 或 JSON 琴谱");
    return decodeFile(file);
  });
}
function pauseBoth() {
  scrubbing = resume = false;
  if (practice.value) practiceView.value?.pause();
  else pause();
}
async function changeScore(
  read: () => Promise<Score | undefined>,
  play = false,
) {
  if (picking.value || switching.value) return;
  picking.value = true;
  const inPractice = practice.value;
  pauseBoth();
  toast.value = "";
  try {
    const parsed = await read();
    if (!parsed) return;
    libraryOpen.value = false;
    acceptScore(parsed);
    saving = rememberScore(parsed)
      .then((item) => {
        entries.value = [
          item,
          ...entries.value.filter((s) => s.id !== item.id),
        ];
        if (sheet.value === parsed) currentId.value = item.id;
      })
      .catch(() => {
        if (sheet.value === parsed) notify("琴谱已载入，但未能保存到本机歌单");
      });
  } catch (e) {
    notify(
      e instanceof SyntaxError
        ? "无法读取，请选择 Sky Studio TXT / JSON"
        : e instanceof Error
          ? e.message
          : String(e),
    );
    return;
  } finally {
    picking.value = false;
  }
  // The practice view needs the new score and clock before a deliberate start.
  if (play) {
    await nextTick();
    if (inPractice !== practice.value || switching.value) return;
    if (inPractice) practiceView.value?.toggle();
    else start();
  }
}
async function restoreLibrary() {
  try {
    entries.value = await listScores();
    for (const item of entries.value) {
      if (sheet.value || picking.value) return;
      const score = await readScore(item.id).catch(() => undefined);
      if (sheet.value || picking.value) return;
      if (score) {
        acceptScore(score, item.id);
        return;
      }
    }
  } catch {
    notify("无法读取本机歌单，仍可手动导入");
  }
}
async function openLibrary() {
  if (picking.value || switching.value) return;
  pauseBoth();
  toast.value = "";
  detail.value = false;
  if (mini.value) await collapse();
  libraryOpen.value = true;
}
function selectItem(item: LibraryItem, play: boolean) {
  return changeScore(async () => {
    const score = await readScore(item.id);
    if (!score) throw Error("未找到这份琴谱，请重新导入");
    return score;
  }, play);
}
async function removeItem(item: LibraryItem) {
  if (picking.value) return;
  picking.value = true;
  try {
    await removeScore(item.id);
    entries.value = entries.value.filter((s) => s.id !== item.id);
    if (currentId.value === item.id) currentId.value = "";
  } catch {
    notify("移除失败，请重试");
  } finally {
    picking.value = false;
  }
}
function start() {
  if (playerInactive.value || libraryOpen.value || picking.value) return;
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
  if (picking.value || playerInactive.value) return;
  if (playing.value) pause();
  else if (swallowToggle) swallowToggle = false;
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

const sliderValue = computed<number[]>({
  get: () => [pos.value],
  set: (value) => {
    if (value.length) pos.value = value[0];
  },
});
let scrubbing = false,
  resume = false;
function beginScrub() {
  scrubbing = true;
  resume = playing.value;
  if (playing.value) pause();
}
function endScrub() {
  if (!scrubbing) return;
  scrubbing = false;
  if (resume && pos.value < d.value) start();
  resume = false;
}
function sliderKey(e: KeyboardEvent) {
  const target =
    e.key === "Home"
      ? 0
      : e.key === "End"
        ? d.value
        : e.key === "ArrowLeft"
          ? pos.value - 5000
          : e.key === "ArrowRight"
            ? pos.value + 5000
            : null;
  if (target === null) return;
  e.preventDefault();
  e.stopPropagation();
  seek(target);
}

async function enterPractice() {
  if (picking.value || playerInactive.value) return;
  if (!native) return notify("跟练需要 Windows 版和光遇游戏窗口");
  if (!sheet.value) await chooseScore();
  if (!sheet.value || playerInactive.value) return;
  switching.value = true;
  scrubbing = resume = false;
  toast.value = "";
  gen++;
  playing.value = false;
  try {
    await queue;
    await invoke("silence");
    if (!pinned.value) await win?.setAlwaysOnTop(true);
    practice.value = true;
  } catch (error) {
    notify(String(error));
  } finally {
    switching.value = false;
  }
}
async function exitPractice(reason?: string) {
  if (switching.value) return;
  switching.value = true;
  practiceView.value?.pause();
  try {
    await invoke("guide_close");
    if (mini.value) await collapse();
    if (!pinned.value) await win?.setAlwaysOnTop(false);
    practice.value = false;
    if (reason) notify(reason);
  } catch (error) {
    notify(String(error));
    practice.value = false;
  } finally {
    switching.value = false;
  }
}

onMounted(async () => {
  void restoreLibrary();
  window.addEventListener("pointerup", endScrub);
  window.addEventListener("pointercancel", endScrub);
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
          armSwallow();
          pause();
          if (!document.hasFocus()) notify("请切回光遇并松开组合键后再播放");
        }
      },
    );
    await listen("toggle-play", () => {
      if (libraryOpen.value || picking.value) return;
      if (practice.value) practiceView.value?.toggle();
      else if (sheet.value) toggle();
    });
    await listen("halt", () => {
      if (playerInactive.value) return practiceView.value?.pause();
      pause();
      pos.value = 0;
    });
  }
  window.addEventListener("keydown", (e) => {
    if (e.repeat || picking.value || switching.value || e.altKey) return;
    if (e.ctrlKey && e.code === "KeyL") {
      e.preventDefault();
      if (libraryOpen.value) libraryOpen.value = false;
      else void openLibrary();
      return;
    }
    if (e.ctrlKey && e.code === "KeyO") {
      e.preventDefault();
      void chooseScore();
      return;
    }
    if (libraryOpen.value || practice.value || e.ctrlKey) return;
    const el = e.target instanceof HTMLElement ? e.target : null;
    if (el?.closest('[data-slot="slider"]')) return;
    if (e.key === "Escape") {
      if (detail.value) detail.value = false;
      else pause();
    }
    if (e.code === "Space" && !el?.closest("button")) {
      e.preventDefault();
      toggle();
    }
    if (!sheet.value) return;
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      seek(pos.value - 5000);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      seek(pos.value + 5000);
    } else if (e.key === "Home") {
      e.preventDefault();
      seek(0);
    } else if (e.key === "End") {
      e.preventDefault();
      seek(d.value);
    }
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
  if (practice.value) await exitPractice();
  pause();
  await Promise.all([queue, saving]);
  await win?.close();
}
async function pin() {
  await win?.setAlwaysOnTop(!pinned.value);
  pinned.value = !pinned.value;
}
</script>

<template>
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
  <LibraryPanel
    v-if="libraryOpen"
    :entries="entries"
    :current-id="currentId"
    :practice="practice"
    :busy="picking"
    @back="libraryOpen = false"
    @select="selectItem"
    @remove="removeItem"
    @choose="chooseScore"
    @dropped="load"
  />
  <Practice
    v-if="practice && sheet"
    v-show="!libraryOpen"
    ref="practiceView"
    :score="sheet"
    :mini="mini"
    :busy="picking"
    :library-open="libraryOpen"
    @choose="chooseScore"
    @dropped="load"
    @library="openLibrary"
    @exit="exitPractice"
    @collapse="collapse"
    @hide="hide"
    @close="close"
  />
  <main
    v-else-if="mini && !libraryOpen"
    :class="[
      'relative grid h-screen w-screen select-none grid-cols-[1fr_34px_52px] items-stretch gap-1 rounded-md border-2 border-border/70 bg-background/75 p-1.5 text-foreground',
      drag && 'ring-2 ring-slate-400',
    ]"
    @dragenter.prevent="onDragEnter"
    @dragover.prevent
    @dragleave.prevent="onDragLeave"
    @drop.prevent="onDrop"
    @contextmenu.prevent
  >
    <div
      class="flex min-w-0 flex-col justify-between gap-0.5 pb-0.5"
      data-tauri-drag-region
    >
      <span
        class="pointer-events-none truncate text-[10px] leading-none font-semibold"
      >
        {{ sheet?.title }}
      </span>
      <Slider
        v-model="sliderValue"
        :max="d"
        :step="1"
        class="[&_[data-slot=slider-thumb]]:size-2 [&_[data-slot=slider-track]]:h-0.5"
        @pointerdown="beginScrub"
        @keydown.capture="sliderKey"
      />
    </div>
    <Button
      variant="outline"
      size="icon-sm"
      class="size-7 justify-self-center border-2 border-slate-400/70"
      @click="toggle"
      :title="(playing ? '暂停' : '游戏弹奏') + ' · Ctrl + Alt + P'"
    >
      <Pause v-if="playing" /><Play v-else />
    </Button>
    <div class="flex items-stretch justify-end gap-0.5">
      <Button
        variant="ghost"
        size="icon-sm"
        class="h-full w-6"
        @click="collapse"
        title="展开"
      >
        <Maximize2 />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        class="h-full w-6"
        @click="hide"
        title="隐藏到托盘 · Ctrl + Alt + H"
      >
        <Minus />
      </Button>
    </div>
    <div
      v-if="toast"
      class="pointer-events-none absolute inset-1 grid place-items-center rounded-md border border-border bg-card/95 text-center text-[10px]"
      role="status"
    >
      {{ toast }}
    </div>
  </main>

  <main
    v-else-if="!libraryOpen"
    :inert="switching"
    class="relative flex h-screen w-screen select-none flex-col gap-1 overflow-hidden rounded-[17px] border border-white/15 bg-[#0b1221]/75 px-[7px] py-1.5 text-foreground"
    @dragenter.prevent="onDragEnter"
    @dragover.prevent
    @dragleave.prevent="onDragLeave"
    @drop.prevent="onDrop"
    @contextmenu.prevent
  >
    <header
      data-tauri-drag-region
      class="flex h-8 shrink-0 items-center gap-0.5"
    >
      <Button
        variant="ghost"
        size="icon-sm"
        class="size-7"
        @click="detail = !detail"
        :title="detail ? '返回' : '曲目信息及快捷键'"
      >
        <ChevronLeft v-if="detail" /><Info v-else />
      </Button>
      <template v-if="sheet && !detail">
        <Button
          variant="ghost"
          size="icon-sm"
          class="h-7 w-10 text-xs tabular-nums"
          @click="changeSpeed"
          title="切换倍速"
        >
          {{ speed }}×
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="size-7"
          :class="{ 'bg-accent text-accent-foreground': repeat }"
          @click="repeat = !repeat"
          :title="repeat ? '取消单曲循环' : '单曲循环'"
        >
          <Repeat1 v-if="repeat" /><Repeat v-else />
        </Button>
      </template>
      <div class="flex min-w-0 flex-1 items-center px-1" data-tauri-drag-region>
        <span
          v-if="detail || !sheet"
          class="pointer-events-none truncate text-[13px] font-semibold"
        >
          {{ detail ? "曲目信息及快捷键" : "LightMeetsPiano" }}
        </span>
      </div>
      <Button
        v-if="!detail"
        variant="secondary"
        size="xs"
        class="h-7"
        :disabled="picking || switching"
        title="打开跟练提示，不发送按键"
        @click="enterPractice"
      >
        <Piano />跟练
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        class="size-7"
        @click="pin"
        :title="pinned ? '取消置顶' : '置顶'"
      >
        <Pin v-if="pinned" /><PinOff v-else />
      </Button>
      <Button
        v-if="sheet"
        variant="ghost"
        size="icon-sm"
        class="size-7"
        @click="collapse"
        title="收成窄条"
      >
        <Minimize2 />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        class="size-7"
        @click="hide"
        title="隐藏到托盘 · Ctrl + Alt + H"
      >
        <Minus />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        class="size-7 hover:bg-destructive hover:text-white dark:hover:bg-destructive"
        @click="close"
        title="退出"
      >
        <X />
      </Button>
    </header>

    <section
      v-if="detail"
      class="flex min-h-0 flex-1 flex-col justify-center gap-1 rounded-[11px] bg-white/6 p-2 text-[13px]"
    >
      <strong class="truncate">{{ sheet?.title || "LightMeetsPiano" }}</strong>
      <p class="text-muted-foreground">
        {{ sheet ? `本次已发送 ${sent} 次按键` : "拖动标题移动窗口" }}
      </p>
      <div class="flex items-center justify-between gap-2">
        <span>打开琴谱</span>
        <kbd
          class="rounded border border-border px-1.5 text-[11px] text-muted-foreground"
          >Ctrl + O</kbd
        >
      </div>
      <div class="flex items-center justify-between gap-2">
        <span>隐藏 / 唤回</span>
        <kbd
          class="rounded border border-border px-1.5 text-[11px] text-muted-foreground"
          >Ctrl + Alt + H</kbd
        >
      </div>
      <div class="flex items-center justify-between gap-2">
        <span>播放 / 暂停</span>
        <kbd
          class="rounded border border-border px-1.5 text-[11px] text-muted-foreground"
          >Ctrl + Alt + P</kbd
        >
      </div>
    </section>

    <section
      v-else-if="!sheet"
      class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3"
    >
      <div class="flex items-center gap-1.5">
        <Button
          variant="outline"
          class="h-9 border-slate-400/60! px-4"
          :disabled="picking"
          @click="chooseScore"
          title="打开琴谱 · Ctrl + O"
        >
          <FolderOpen />打开琴谱
        </Button>
        <Button
          variant="ghost"
          size="icon"
          title="歌单 · Ctrl + L"
          :disabled="picking"
          @click="openLibrary"
          ><ListMusic
        /></Button>
      </div>
      <span class="text-xs text-muted-foreground"
        >拖入 TXT / JSON 琴谱，或按 Ctrl + O</span
      >
    </section>

    <template v-else>
      <section
        class="grid min-h-0 flex-1 grid-cols-[3fr_2fr] grid-rows-2 gap-2"
      >
        <div
          class="row-span-2 flex flex-col justify-center gap-1 overflow-hidden pl-2"
        >
          <h1 class="mb-1 truncate font-semibold" :title="sheet.title">
            {{ sheet.title }}
          </h1>
          <p class="truncate text-xs text-slate-300" :title="sheet.author">
            作者　{{ sheet.author }}
          </p>
          <p
            class="truncate text-xs text-slate-300"
            :title="sheet.transcribedBy"
          >
            谱者　{{ sheet.transcribedBy }}
          </p>
        </div>
        <div
          class="flex items-center overflow-hidden rounded-[11px] bg-white/8"
        >
          <Button
            variant="ghost"
            class="h-full flex-1 gap-1.5 px-1!"
            title="歌单 · Ctrl + L"
            :disabled="picking"
            @click="openLibrary"
            ><ListMusic /> 歌单</Button
          >
          <span class="h-4 w-px bg-white/15"></span>
          <Button
            variant="ghost"
            size="icon"
            class="h-full"
            :disabled="picking"
            @click="chooseScore"
            title="更换琴谱 · Ctrl + O"
            ><FolderOpen
          /></Button>
        </div>
        <Button
          variant="ghost"
          class="h-full rounded-[11px] bg-white/15 hover:bg-white/22 dark:hover:bg-white/22"
          @click="toggle"
          :title="(playing ? '暂停' : '游戏弹奏') + ' · Ctrl + Alt + P'"
        >
          <Pause v-if="playing" fill="currentColor" /><Play
            v-else
            fill="currentColor"
          />
          <span>{{ playing ? "暂停" : "弹奏" }}</span>
        </Button>
      </section>
      <div class="flex h-6 items-center gap-2">
        <span
          class="w-9 shrink-0 text-right text-[11px] tabular-nums text-muted-foreground"
        >
          {{ time(pos) }}
        </span>
        <Slider
          v-model="sliderValue"
          :max="d"
          :step="1"
          class="flex-1"
          @pointerdown="beginScrub"
          @keydown.capture="sliderKey"
        />
        <span
          class="w-9 shrink-0 text-[11px] tabular-nums text-muted-foreground"
        >
          {{ time(d) }}
        </span>
      </div>
    </template>

    <div
      class="pointer-events-none absolute inset-0 z-10 grid place-items-center rounded-md border-2 border-dashed border-slate-400 bg-background/90 text-sm transition-opacity duration-150"
      :class="drag ? 'opacity-100' : 'opacity-0'"
      :aria-hidden="!drag"
    >
      松开以导入琴谱
    </div>
  </main>
  <div
    v-if="toast && (!mini || practice)"
    class="pointer-events-none fixed inset-x-1 bottom-1 z-20 grid min-h-9 place-items-center rounded-lg border border-border bg-card/95 px-2 text-center text-[11px] text-foreground"
    role="status"
  >
    {{ toast }}
  </div>
</template>
