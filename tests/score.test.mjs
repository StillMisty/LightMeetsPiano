// Run with Node 22.18+ using node --test tests/score.test.mjs
import { readSheet, decodeFile, time } from "../src/player/score.ts";
import assert from "node:assert/strict";
import test from "node:test";

const raw = (songNotes) => JSON.stringify([{ name: "测试", songNotes }]);
const note = (time, key = "1Key0") => ({ time, key });
const LEGACY_KEY = "TB,R&Q}-ULFXF7={nU7v?fy#Khr9Mhuu";
const LEGACY_SIGNATURE = "ztB_kaFeQe/wa8Kq{r_jz!r=P])hQL(f";
const encryptedLegacyText = (text) =>
  Array.from(
    text,
    (ch, i) =>
      ch.charCodeAt(0) + LEGACY_KEY.charCodeAt(i % LEGACY_KEY.length) - 100,
  );
const legacy = (notes, extra = {}) =>
  JSON.stringify([
    {
      name: "旧谱",
      author: "作者",
      transcribedBy: "谱者",
      bpm: 528,
      bitsPerPage: 16,
      pitchLevel: 0,
      isEncrypted: true,
      keyVersion: 1,
      ...extra,
      songNotes: encryptedLegacyText(JSON.stringify(notes) + LEGACY_SIGNATURE),
    },
  ]);

test("keeps simultaneous notes but removes duplicate presses", () => {
  const score = readSheet(raw([note(90), note(0, "Key14"), note(0), note(0)]));
  assert.deepEqual(score.notes, [
    [0, 0],
    [0, 14],
    [90, 0],
  ]);
  assert.equal(score.duration, 1090);
  assert.equal(time(3600000), "60:00");
});

test("reads UTF-8 and both UTF-16 byte orders", async () => {
  const sheet = "\ufeff" + raw([note(0)]);
  const le = Buffer.from(sheet, "utf16le");
  for (const body of [Buffer.from(sheet), le, Buffer.from(le).swap16()]) {
    const score = await decodeFile(new File([body], "test.txt"));
    assert.equal(score.title, "测试");
  }
});

test("rejects invalid, encrypted and oversized inputs", async () => {
  for (const notes of [
    [],
    [note(-1)],
    [note(0, "Key15")],
    [note("1")],
    [note(3600000)],
  ])
    assert.throws(() => readSheet(raw(notes)));
  assert.throws(() => readSheet('{"isEncrypted":true}'));
  await assert.rejects(
    decodeFile(new File([new Uint8Array(8 * 1024 * 1024 + 1)], "large.txt")),
  );
});

test("preserves author and transcription credits", () => {
  const score = readSheet(
    JSON.stringify({
      author: "作者",
      transcribedBy: "谱者",
      songNotes: [note(0)],
    }),
  );
  assert.equal(score.author, "作者");
  assert.equal(score.transcribedBy, "谱者");
});

test("decrypts old Sky Studio numeric songNotes", () => {
  const score = readSheet(
    legacy([
      note(1808, "1Key3"),
      note(1356, "1Key5"),
      note(1808, "1Key9"),
      note(1808, "1Key9"),
    ]),
  );
  assert.equal(score.title, "旧谱");
  assert.equal(score.author, "作者");
  assert.equal(score.transcribedBy, "谱者");
  assert.deepEqual(score.notes, [
    [1356, 5],
    [1808, 3],
    [1808, 9],
  ]);
  assert.equal(score.duration, 2808);
});

test("reads old encrypted scores from UTF-16 files and limits decrypted notes", async () => {
  const notes = Array.from({ length: 3000 }, (_, i) => note(i * 10));
  const text = legacy(notes);
  assert.ok(JSON.parse(text)[0].songNotes.length > 60000);
  const le = Buffer.from(text, "utf16le");
  const bytes = Buffer.concat([Buffer.from([0xff, 0xfe]), le]);
  const score = await decodeFile(new File([bytes], "legacy.txt"));
  assert.equal(score.notes.length, 3000);
  assert.deepEqual(score.notes.at(-1), [29990, 0]);
});

test("rejects damaged or unsupported encrypted scores", () => {
  assert.throws(() =>
    readSheet(
      JSON.stringify([
        {
          isEncrypted: true,
          keyVersion: 2,
          songNotes: encryptedLegacyText(JSON.stringify([note(0)])),
        },
      ]),
    ),
  );
  assert.throws(() =>
    readSheet(
      JSON.stringify([{ isEncrypted: true, keyVersion: 1, songNotes: [] }]),
    ),
  );
  assert.throws(() =>
    readSheet(
      JSON.stringify([
        { isEncrypted: true, keyVersion: 1, songNotes: [75, "x"] },
      ]),
    ),
  );
  assert.throws(() => readSheet(legacy([])));
  assert.throws(() =>
    readSheet(
      JSON.stringify([
        { isEncrypted: true, keyVersion: 1, songNotes: [75, 89, -22] },
      ]),
    ),
  );
});
