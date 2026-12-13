// Run with Node 22.18+ using node --test tests/score.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { readSheet, decodeFile, time } from "../src/player/score.ts";

const raw = (songNotes) => JSON.stringify([{ name: "测试", songNotes }]);
const note = (time, key = "1Key0") => ({ time, key });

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
