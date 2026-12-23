<script setup lang="ts">
import type { LibraryItem } from "./library";
import { time } from "./score";
import { ChevronLeft, Play, Plus, Search, X } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";

const props = defineProps<{
  entries: LibraryItem[];
  currentId: string;
  practice: boolean;
  busy: boolean;
}>();
const emit = defineEmits<{
  back: [];
  select: [item: LibraryItem, play: boolean];
  remove: [item: LibraryItem];
  choose: [];
  dropped: [file: File];
}>();
const query = ref(""),
  searching = ref(false),
  searchField = ref<HTMLInputElement>(),
  confirming = ref("");
const matches = computed(() => {
  const q = query.value.trim().toLowerCase();
  return q
    ? props.entries.filter((item) =>
        [item.title, item.author, item.transcribedBy].some((s) =>
          s.toLowerCase().includes(q),
        ),
      )
    : props.entries;
});
function back() {
  if (props.busy) return;
  if (confirming.value) confirming.value = "";
  else if (searching.value) {
    searching.value = false;
    query.value = "";
  } else emit("back");
}
async function search() {
  confirming.value = "";
  searching.value = true;
  await nextTick();
  searchField.value?.focus();
}
function shortcut(event: KeyboardEvent) {
  if (event.isComposing || event.repeat) return;
  if (event.key === "Escape") {
    event.preventDefault();
    back();
  } else if (event.ctrlKey && event.code === "KeyF") {
    event.preventDefault();
    void search();
  }
}
onMounted(() => window.addEventListener("keydown", shortcut));
onBeforeUnmount(() => window.removeEventListener("keydown", shortcut));
</script>

<template>
  <main
    class="library-panel flex h-screen w-screen select-none flex-col overflow-hidden"
    :inert="busy"
    @dragover.prevent
    @drop.prevent="
      $event.dataTransfer?.files[0] &&
      emit('dropped', $event.dataTransfer.files[0])
    "
    @contextmenu.prevent
  >
    <header
      class="flex h-8 shrink-0 items-center gap-0.5"
      data-tauri-drag-region
    >
      <button title="返回 · Esc" @click="back"><ChevronLeft /></button>
      <input
        v-if="searching"
        ref="searchField"
        v-model="query"
        type="search"
        placeholder="搜索曲名、作者或谱者"
        aria-label="搜索歌单"
        class="min-w-0 flex-1 rounded-lg bg-white/10 px-2.5 py-1 text-xs outline-none"
        @input="confirming = ''"
      />
      <template v-else>
        <h1
          class="pointer-events-none flex flex-1 items-baseline gap-2 pl-1 text-[13px] font-semibold"
        >
          歌单
          <span class="text-[11px] font-normal text-slate-300"
            >{{ entries.length }} 首</span
          >
        </h1>
        <button title="搜索歌单" @click="search"><Search /></button>
      </template>
      <button title="导入琴谱 · Ctrl + O" @click="emit('choose')">
        <Plus />
      </button>
    </header>
    <ul v-if="matches.length" class="mt-1 min-h-0 flex-1 overflow-y-auto">
      <li
        v-for="item in matches"
        :key="item.id"
        class="flex h-11 items-center rounded-[10px] px-0.5"
        :class="item.id === currentId ? 'bg-white/13' : 'hover:bg-white/6'"
      >
        <template v-if="confirming !== item.id">
          <button
            :title="(practice ? '跟练 ' : '弹奏 ') + item.title"
            class="launch"
            @click="emit('select', item, true)"
          >
            <Play fill="currentColor" />
          </button>
          <button
            class="track flex min-w-0 flex-1 items-center gap-1.5 px-1"
            :title="'选择 ' + item.title"
            :aria-current="item.id === currentId"
            @click="emit('select', item, false)"
          >
            <span class="min-w-0 flex-1 text-left">
              <span
                class="block truncate text-[13px] font-medium leading-[18px]"
                >{{ item.title }}</span
              >
              <span
                class="block truncate text-[10.5px] leading-[15px] text-slate-300"
              >
                {{ item.author
                }}<template
                  v-if="
                    item.transcribedBy !== '佚名' &&
                    item.transcribedBy !== item.author
                  "
                >
                  · {{ item.transcribedBy }} 制谱</template
                >
              </span>
            </span>
            <span class="text-[11px] text-slate-300">{{
              time(item.duration)
            }}</span>
          </button>
          <button
            class="remove"
            :title="'从歌单移除 ' + item.title"
            @click="confirming = item.id"
          >
            <X />
          </button>
        </template>
        <template v-else>
          <div class="min-w-0 flex-1 pl-2 text-xs">
            <p class="truncate">{{ item.title }}</p>
            <p class="text-[10px] text-slate-300">仅从歌单移除，保留原文件</p>
          </div>
          <button class="action" @click="confirming = ''">取消</button>
          <button
            class="action text-rose-200"
            title="确认移除"
            @click="
              emit('remove', item);
              confirming = '';
            "
          >
            移除
          </button>
        </template>
      </li>
    </ul>
    <div
      v-else
      class="flex flex-1 flex-col items-center justify-center gap-1 pb-3 text-[13px]"
    >
      <template v-if="entries.length">没有找到匹配的琴谱</template>
      <template v-else>
        <button class="action bg-white/10" @click="emit('choose')">
          <Plus /> 导入琴谱
        </button>
        <p class="pt-1 text-[11px] text-slate-300">
          导入后会自动保存在这台电脑上
        </p>
      </template>
    </div>
  </main>
</template>

<style scoped>
.library-panel {
  padding: 6px 7px 4px;
  border: 1px solid rgb(222 234 255 / 16%);
  border-radius: 17px;
  color: #f3f6fb;
  background: rgb(11 18 33 / 76%);
  font-family: "Segoe UI", "Microsoft YaHei UI", sans-serif;
  font-variant-numeric: tabular-nums;
}
ul {
  scrollbar-width: thin;
  scrollbar-color: rgb(222 234 255 / 23%) transparent;
}
button {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 29px;
  height: 29px;
  border-radius: 8px;
  cursor: pointer;
}
button:hover {
  background: rgb(222 234 255 / 12%);
}
button:focus-visible {
  outline: 1px solid #ccdcf7;
}
button.track {
  width: auto;
  height: 40px;
  background: transparent;
}
button.action {
  width: auto;
  gap: 4px;
  padding: 0 10px;
  font-size: 12px;
}
svg {
  width: 16px;
  height: 16px;
}
.launch svg,
.remove svg {
  width: 13px;
  height: 13px;
}
.remove {
  color: #adbacd;
}
</style>
