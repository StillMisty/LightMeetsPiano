// A score has onsets, not sampled audio. Keep source milliseconds throughout.
export type Pair = [number, number];
export interface Score {
  title: string;
  by: string;
  notes: Pair[];
  duration: number;
  accents: number[];
  peaks: number[];
  intensity: number[];
  hits: number[];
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
  const groups = new Map<number, number[]>();
  for (const [t, key] of notes) {
    if (!groups.has(t)) groups.set(t, []);
    groups.get(t)!.push(key);
  }
  const hits = Array.from(groups.keys()),
    power = new Array<number>(216).fill(0);
  const points = hits.map((t, i) => {
    const keys = groups.get(t)!,
      high = keys[keys.length - 1],
      gap = t - (hits[i - 1] ?? t - 700);
    const weight = 1 + 0.72 * (keys.length - 1) + high / 24;
    power[Math.floor((t * power.length) / duration)] += weight;
    return { t, value: weight + Math.min(gap, 1000) / 1000 };
  });
  // Long-term intensity picks the crest. Local accents favor chords and attacks after rests.
  const smooth = (a: number[], radius: number) =>
    a.map((_, i) => {
      let v = 0;
      for (let j = -radius; j <= radius; j++)
        v += (a[i + j] || 0) * (radius + 1 - Math.abs(j));
      return v / (radius + 1) ** 2;
    });
  const steep = smooth(power, 2),
    broad = smooth(power, 6);
  const all = power.map((x, i) => x * 0.25 + steep[i] * 0.42 + broad[i] * 0.33);
  const mx = Math.max(0.1, ...all);
  const intensity = all.map((v) => Math.pow(v / mx, 2.12));
  const ordered = points.slice().sort((a, b) => b.value - a.value || a.t - b.t);
  const accents: number[] = [];
  for (const p of ordered) {
    if (
      accents.length >= Math.min(20, Math.max(1, Math.floor(hits.length / 3)))
    )
      break;
    if (accents.every((t) => Math.abs(p.t - t) > Math.max(1000, duration / 29)))
      accents.push(p.t);
  }
  accents.sort((a, b) => a - b);
  const peaks: number[] = [];
  const ranked = broad.map((x, i) => ({ x, i })).sort((a, b) => b.x - a.x);
  const top = ranked[0].x;
  const mean = broad.reduce((a, b) => a + b, 0) / broad.length;
  if (hits.length >= 8 && duration >= 5000 && top > mean * 1.08) {
    for (const { x, i } of ranked) {
      if (
        x < top * 0.83 ||
        peaks.length >= Math.min(3, Math.ceil(duration / 80000))
      )
        break;
      const mid = ((i + 0.5) * duration) / 216;
      const local = ordered.find(
        (p) => Math.abs(p.t - mid) < Math.max(500, duration / 95),
      );
      if (
        local &&
        peaks.every(
          (t) => Math.abs(t - local.t) > Math.max(12000, duration * 0.18),
        )
      )
        peaks.push(local.t);
    }
  }
  return {
    title: String(s.name || "未命名曲谱").slice(0, 140),
    by: [s.author, s.transcribedBy].filter(Boolean).join(" · ").slice(0, 240),
    notes,
    duration,
    accents,
    peaks,
    intensity,
    hits,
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
