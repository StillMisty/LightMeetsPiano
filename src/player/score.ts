// Timestamps stay in score milliseconds at every playback speed.
export type Pair = [number, number];
export interface Score {
  title: string;
  author: string;
  transcribedBy: string;
  notes: Pair[];
  duration: number;
}
export function readSheet(raw: string): Score {
  const data = JSON.parse(raw.replace(/^\uFEFF/, ""));
  const s = Array.isArray(data) ? data[0] : data;
  if (!s || s.isEncrypted) throw Error("请选择未加密的 TXT 谱");
  if (
    !Array.isArray(s.songNotes) ||
    !s.songNotes.length ||
    s.songNotes.length > 60000
  )
    throw Error("琴谱需含 1 至 60000 个音符");
  const notes: Pair[] = s.songNotes
    .map((n: any, i: number) => {
      const key =
        typeof n?.key === "string" && /^(?:\d+)?Key([0-9]|1[0-4])$/.exec(n.key);
      if (!key || !Number.isFinite(n.time) || n.time < 0 || n.time > 3599000)
        throw Error("请检查第 " + (i + 1) + " 个音符");
      return [Math.round(n.time), Number(key[1])];
    })
    .sort((a: Pair, b: Pair) => a[0] - b[0] || a[1] - b[1])
    .filter(
      (v: Pair, i: number, a: Pair[]) =>
        !i || v[0] !== a[i - 1][0] || v[1] !== a[i - 1][1],
    );
  const duration = notes[notes.length - 1][0] + 1000;
  return {
    title: String(s.name || "未命名曲谱").slice(0, 140),
    author: String(s.author || "佚名").slice(0, 140),
    transcribedBy: String(s.transcribedBy || "佚名").slice(0, 140),
    notes,
    duration,
  };
}
export function time(ms: number) {
  const sec = Math.floor(ms / 1000);
  return [Math.floor(sec / 60), sec % 60]
    .map((n) => ("0" + n).slice(-2))
    .join(":");
}
export async function decodeFile(file: File) {
  if (file.size > 8 * 1024 * 1024) throw Error("请选择 8 MB 以内的谱子");
  const a = new Uint8Array(await file.arrayBuffer());
  const fmt =
    a[0] === 255 && a[1] === 254
      ? "utf-16le"
      : a[0] === 254 && a[1] === 255
        ? "utf-16be"
        : "utf-8";
  return readSheet(new TextDecoder(fmt).decode(a));
}
