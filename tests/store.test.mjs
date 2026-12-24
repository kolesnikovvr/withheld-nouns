// Run with: node --test tests/store.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { FIRST_DAY, address, asks, choose, counts, dayOf, fit, merge, newSheet, noteFinished, read, streak, unfinished } from "../docs/store.js";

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

test("unfinished sheets can be found again, most recent first", () => {
  const touched = (opened, last) => ({ ...newSheet(opened), pencil: { 0: 1 }, last });
  const store = read(null);
  assert.deepEqual(unfinished(store, day, null), [], "nothing saved");
  store.sheets = {
    "practice 7 3": touched(day - 2, 500),
    [`daily ${day - 2}`]: touched(day - 2, 900),
    [`daily ${day - 1}`]: { ...newSheet(day - 1), last: 700 }, // only opened, but it still counts
    [`daily ${day - 3}`]: newSheet(day - 3), // only opened, long ago
    "practice 8 3": newSheet(day), // nothing to go back for
    "practice 9 3": { ...touched(day, 999), done: true },
    [daily]: touched(day, 999), // has its own button
  };
  const ids = [`daily ${day - 2}`, `daily ${day - 1}`, "practice 7 3"];
  assert.deepEqual(unfinished(store, day, daily), ids);
  assert.deepEqual(unfinished(store, day, ids[0]), ids.slice(1), "not the open one");
  assert.deepEqual(unfinished(read(JSON.stringify(store)), day, null), ids, "after a restart");
  // Each address opens the very sheet, also before the tutorial was finished.
  for (const id of ids) assert.deepEqual(choose(address(id, day), day, false), { open: id });
});

test("sheets saved by the first version, or damaged, are handled", () => {
  // No `last` in these: they go by the day they were opened.
  const old = (opened) => ({ opened, ink: { 0: 1 }, pencil: {}, off: {}, ticks: [], marks: {}, slips: 0, hints: 0, hintAt: null, time: 9, done: false });
  const sheets = { "practice 7 3": old(day), [`daily ${day - 1}`]: old(day - 1), "daily x": old(day), "daily 1": old(day), [`daily ${day + 1}`]: old(day), "practice 9999999999 3": old(day), "practice 5 9": old(day), "practice 6 1": { ink: 3 } };
  assert.deepEqual(unfinished(read(JSON.stringify({ sheets })), day, null), ["practice 7 3", `daily ${day - 1}`]);
});

test("starting another practice sheet keeps unfinished ones, up to five", () => {
  const store = read(null);
  for (let n = 1; n <= 8; n += 1) store.sheets[`practice ${n} 0`] = { ...newSheet(day), ink: { 0: 0 }, last: n };
  store.sheets["practice 9 0"] = { ...newSheet(day), ink: { 0: 0 }, last: 99, done: true };
  store.sheets["practice 10 0"] = newSheet(day);
  store.sheets["practice 11 0"] = newSheet(day);
  const kept = Object.keys(merge(store, store, "practice 11 0").sheets).map((id) => Number(id.split(" ")[1]));
  assert.deepEqual(kept.sort((a, b) => a - b), [4, 5, 6, 7, 8, 11]);
});

test("the question belongs to the third, fourth and fifth finished sheet", () => {
  const ids = [daily, "practice 1 0", "practice 2 0", "practice 3 0", "practice 4 0", "practice 5 0", "practice 6 0"];
  let store = read(null);
  const shown = ids.filter((id) => {
    noteFinished(store, id);
    noteFinished(store, id); // finishing it again changes nothing
    store = read(JSON.stringify(store));
    return asks(store, id);
  });
  assert.deepEqual(shown, ids.slice(2, 5));
  assert.equal(asks(store, "practice 2 0"), true, "still there when reopened");
  noteFinished(store, "tutorial");
  assert.equal(store.finished.includes("tutorial"), false);
  // Dismissed in one tab, it stays dismissed after a save from the other.
  const other = structuredClone(store);
  store.quiet = true;
  assert.equal(asks(merge(store, other, null), "practice 2 0"), false);
  assert.equal(asks(merge(other, store, null), "practice 2 0"), false);
  assert.equal(read(JSON.stringify(store)).quiet, true);
});

test("finished sheets from two tabs, the first version or damaged data", () => {
  const a = read(null);
  const b = read(null);
  noteFinished(a, daily);
  noteFinished(b, "practice 1 0");
  assert.deepEqual(merge(a, b, null).finished, [daily, "practice 1 0"]);
  const sheets = {};
  for (let n = 0; n < 4; n += 1) sheets[`daily ${day + n}`] = { ...newSheet(day), done: true };
  assert.equal(read(JSON.stringify({ sheets })).finished.length, 2);
  for (const finished of [3, "x", {}, null]) assert.deepEqual(read(JSON.stringify({ finished, quiet: 1 })), read(null));
  assert.deepEqual(read(JSON.stringify({ finished: [1, null, "x", daily, daily, {}] })).finished, [daily]);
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
