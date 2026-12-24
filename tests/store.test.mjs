// Run with: node --test tests/store.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { FIRST_DAY, choose, counts, dayOf, fit, merge, newSheet, read, streak } from "../docs/store.js";

const day = FIRST_DAY + 3;
const daily = `daily ${day}`;

test("damaged storage never breaks the page", () => {
  const damaged = [null, "", "{", "null", "[]", "3", '{"seen":true,"sheets":null}', '{"sheets":[1]}', '{"sheets":{"daily 1":null,"daily 2":{"ink":3}}}', '{"results":[true]}', '{"results":null}'];
  for (const text of damaged) {
    const store = read(text);
    assert.deepEqual([store.sheets, store.results], [{}, {}], String(text));
  }
  assert.equal(read('{"seen":true,"sheets":null}').seen, true);
  const half = read(`{"sheets":{"${daily}":{"ink":{"0":1},"off":{"1":"x"},"ticks":7,"time":"a"}},"results":{"20813":true,"x":true}}`);
  assert.deepEqual(half.sheets[daily], { ...newSheet(null), ink: { 0: 1 } });
  assert.deepEqual(half.results, { 20813: true });
});

test("marks that do not fit the puzzle are dropped", () => {
  const puzzle = { bars: [{ answer: 0, open: [0, 1] }, { answer: 1, open: [0, 1] }], notes: ["a"] };
  const sheet = { ...newSheet(day), ink: { 0: 1, 7: 0, 1: 1 }, pencil: { 0: 9, 1: 0 }, off: { 0: [1, 5], 9: [1] }, ticks: [0, 4], done: true };
  assert.deepEqual(fit(sheet, puzzle), { ...newSheet(day), ink: { 1: 1 }, off: { 0: [1], 9: [] }, ticks: [0] });
});

test("a second tab does not erase a result", () => {
  const start = read(null);
  // Tab A holds a practice sheet from before tab B finished today's.
  const a = structuredClone(start);
  a.sheets["practice 1 3"] = newSheet(day);
  const b = structuredClone(start);
  b.sheets[daily] = { ...newSheet(day), ink: { 0: 0 }, done: true };
  b.results[day] = true;
  let disk = merge(start, b, daily);
  a.sheets["practice 1 3"].pencil[0] = 1;
  disk = merge(disk, a, "practice 1 3");
  assert.equal(disk.sheets[daily].done, true);
  assert.equal(disk.results[day], true);
  assert.deepEqual(disk.sheets["practice 1 3"].pencil, { 0: 1 });
  // An older, unfinished copy of the same sheet does not undo it either.
  a.sheets[daily] = newSheet(day);
  assert.equal(merge(disk, a, daily).sheets[daily].done, true);
});

test("a sheet finished after midnight counts for the day it belongs to", () => {
  const sheet = { ...newSheet(day), done: true };
  assert.equal(counts(sheet, day), true);
  assert.equal(counts({ ...sheet, opened: day + 1 }, day), false, "opened late");
  assert.equal(counts({ ...sheet, done: false }, day), false);
  assert.equal(counts(sheet, null), false, "practice");
  assert.equal(streak({ [day - 1]: true, [day]: true }, day + 1), 2);
  assert.equal(streak({ [day]: true }, day + 2), 0);
});

test("dates before the first sheet wait", () => {
  assert.equal(FIRST_DAY, dayOf(new Date(2026, 11, 25, 23, 59)));
  assert.equal(dayOf(new Date(2026, 11, 26, 0, 0)), FIRST_DAY + 1);
  for (const hash of ["", "#2026-12-24", "#2024-01-01"]) assert.deepEqual(choose(hash, FIRST_DAY - 1, true), { wait: true });
  assert.deepEqual(choose("", FIRST_DAY - 700, false), { open: "tutorial" });
  assert.deepEqual(choose("#practice-5-3", FIRST_DAY - 1, true), { open: "practice 5 3" });
  assert.deepEqual(choose("", FIRST_DAY, true), { open: `daily ${FIRST_DAY}` });
  assert.deepEqual(choose("#2026-12-25", day, true), { open: `daily ${FIRST_DAY}` });
  assert.deepEqual(choose("#2026-12-24", day, true), { open: daily, missing: true });
  assert.deepEqual(choose("#2030-01-01", day, true), { open: daily, missing: true });
});
