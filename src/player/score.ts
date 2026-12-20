// Timestamps stay in score milliseconds at every playback speed.
export type Pair = [number, number];
export interface Score {
  title: string;
  author: string;
  transcribedBy: string;
  notes: Pair[];
  duration: number;
}

// Old Sky Studio builds stored songNotes as a character-shifted JSON string.
const LEGACY_KEY = "TB,R&Q}-ULFXF7={nU7v?fy#Khr9Mhuu";
const LEGACY_SIGNATURE = "ztB_kaFeQe/wa8Kq{r_jz!r=P])hQL(f";

function decryptLegacyNotes(encrypted: unknown): unknown[] {
  if (!Array.isArray(encrypted) || !encrypted.length)
    throw Error("旧版加密琴谱缺少音符或已损坏");
  let text = "";
  for (let i = 0; i < encrypted.length; i++) {
    const value = encrypted[i];
    const code =
      typeof value === "number" && Number.isInteger(value)
        ? value - LEGACY_KEY.charCodeAt(i % LEGACY_KEY.length) + 100
        : NaN;
    if (code < 0 || code > 0xffff) throw Error("旧版加密琴谱缺少音符或已损坏");
    text += String.fromCharCode(code);
  }
  let notes: unknown;
  try {
    notes = JSON.parse(text.split(LEGACY_SIGNATURE).join(""));
  } catch {
    notes = null;
  }
  if (!Array.isArray(notes)) throw Error("旧版加密琴谱缺少音符或已损坏");
  return notes;
}

export function readSheet(raw: string): Score {
  const data = JSON.parse(raw.replace(/^\uFEFF/, ""));
  const s = Array.isArray(data) ? data[0] : data;
  if (!s || typeof s !== "object")
    throw Error("请选择有效的 Sky Studio TXT 谱");
  let songNotes: unknown = s.songNotes;
  if (s.isEncrypted) {
    if (s.keyVersion !== undefined && s.keyVersion !== 1)
      throw Error("不支持该加密版本的琴谱，请选择未加密的 TXT 谱");
    songNotes = decryptLegacyNotes(songNotes);
  }
  if (
    !Array.isArray(songNotes) ||
    !songNotes.length ||
    songNotes.length > 60000
  )
    throw Error("琴谱需含 1 至 60000 个音符");
  const notes: Pair[] = songNotes
    .map((n: any, i: number): Pair => {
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
