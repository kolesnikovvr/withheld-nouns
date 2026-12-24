// Saved progress and dates, without any page parts, so it can be tested on its own.

export const FIRST_DAY = 20812; // 25 December 2026, see src/generate.rs
export const DAY_MS = 86400000;

const isObject = (v) => typeof v === "object" && v !== null && !Array.isArray(v);
const count = (v) => (Number.isFinite(v) && v >= 0 ? v : 0);

/** The local calendar day, in days since 1 January 1970. */
export function dayOf(date) {
  return Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / DAY_MS);
}

export function newSheet(day) {
  return { opened: day, last: 0, ink: {}, pencil: {}, off: {}, ticks: [], marks: {}, slips: 0, hints: 0, hintAt: null, time: 0, done: false };
}

/** Repairs one stored sheet, or returns null when nothing can be saved. */
function readSheet(raw) {
  if (!isObject(raw) || !isObject(raw.ink)) return null;
  const sheet = newSheet(Number.isInteger(raw.opened) ? raw.opened : null);
  for (const key of ["ink", "pencil", "marks"]) if (isObject(raw[key])) sheet[key] = { ...raw[key] };
  if (isObject(raw.off)) for (const [b, list] of Object.entries(raw.off)) if (Array.isArray(list)) sheet.off[b] = [...list];
  if (Array.isArray(raw.ticks)) sheet.ticks = [...raw.ticks];
  for (const key of ["last", "slips", "hints", "time"]) sheet[key] = count(raw[key]);
  if (typeof raw.hintAt === "string") sheet.hintAt = raw.hintAt;
  sheet.done = raw.done === true;
  return sheet;
}

/** The first five sheets a player finished. More are not needed. */
const firstFive = (ids) => [...new Set(ids)].filter((id) => /^(daily|practice) /.test(id)).slice(0, 5);

/** Reads the stored text. Whatever is damaged is dropped; the rest is kept. */
export function read(text) {
  let raw = null;
  try {
    raw = JSON.parse(text);
  } catch { /* not JSON */ }
  const store = { seen: false, sheets: {}, results: {}, finished: [], quiet: false };
  if (!isObject(raw)) return store;
  store.seen = raw.seen === true;
  store.quiet = raw.quiet === true;
  if (isObject(raw.sheets)) {
    for (const [id, value] of Object.entries(raw.sheets)) {
      const sheet = /^(daily|practice) /.test(id) ? readSheet(value) : null;
      if (sheet) store.sheets[id] = sheet;
    }
  }
  if (isObject(raw.results)) for (const day of Object.keys(raw.results)) if (/^\d+$/.test(day) && raw.results[day] === true) store.results[day] = true;
  // Saved before `finished` existed: count at most two, so that the next one is the third.
  store.finished = Array.isArray(raw.finished) ? firstFive(raw.finished) : Object.keys(store.sheets).filter((id) => store.sheets[id].done).slice(0, 2);
  return store;
}

/** Drops marks that do not belong to this puzzle. */
export function fit(sheet, puzzle) {
  const card = (b, w) => puzzle.bars[b] && puzzle.bars[b].open.includes(w);
  for (const [b, w] of Object.entries(sheet.ink)) if (!puzzle.bars[b] || puzzle.bars[b].answer !== w) delete sheet.ink[b];
  for (const [b, w] of Object.entries(sheet.pencil)) if (!card(b, w) || b in sheet.ink) delete sheet.pencil[b];
  for (const b of Object.keys(sheet.off)) sheet.off[b] = sheet.off[b].filter((w) => card(b, w));
  sheet.ticks = sheet.ticks.filter((i) => i in puzzle.notes);
  sheet.done = Object.keys(sheet.ink).length === puzzle.bars.length;
  return sheet;
}

/**
 * What to write when this tab changed only the sheet `id` (or nothing, when null).
 * Everything else comes from the disk, so another tab's work stays. A finished sheet
 * is never replaced by an unfinished one. Of the other practice sheets only the five newest
 * with unfinished work are kept.
 */
export function merge(disk, mine, id) {
  const out = {
    seen: disk.seen || mine.seen,
    sheets: { ...disk.sheets },
    results: { ...disk.results, ...mine.results },
    finished: firstFive([...disk.finished, ...mine.finished]),
    quiet: disk.quiet || mine.quiet,
  };
  const sheet = id === null ? undefined : mine.sheets[id];
  if (sheet && !(out.sheets[id]?.done && !sheet.done)) out.sheets[id] = sheet;
  if (id?.startsWith("practice ")) {
    const others = Object.keys(out.sheets).filter((key) => key.startsWith("practice ") && key !== id);
    const keep = others.filter((key) => started(out.sheets[key])).sort(newest(out.sheets)).slice(0, 5);
    for (const key of others) if (!keep.includes(key)) delete out.sheets[key];
  }
  return out;
}

/** Is there any unfinished work on it? */
const started = (sheet) =>
  !sheet.done && (sheet.slips > 0 || sheet.hints > 0 || sheet.ticks.length > 0 ||
    [sheet.ink, sheet.pencil].some((marks) => Object.keys(marks).length > 0) ||
    Object.values(sheet.off).some((list) => list.length > 0));

/** Sheets saved before `last` existed go by the day they were opened. */
const when = (sheet) => sheet.last || (sheet.opened ?? 0) * DAY_MS;
const newest = (sheets) => (a, b) => when(sheets[b]) - when(sheets[a]);

/** The address of a stored sheet, or null when it cannot be opened today. */
export function address(id, today) {
  const trial = id.match(/^practice (\d{1,10}) ([0-6])$/);
  if (trial) return Number(trial[1]) < 2 ** 32 ? `#practice-${trial[1]}-${trial[2]}` : null;
  const day = /^daily \d{5}$/.test(id) ? Number(id.slice(6)) : NaN;
  return day >= FIRST_DAY && day <= today ? `#${new Date(day * DAY_MS).toISOString().slice(0, 10)}` : null;
}

/**
 * Sheets to go back to, most recent first, without the one on the desk and without today's,
 * which has its own button. Yesterday's is there even when it was only opened, because
 * it still counts for the streak.
 */
export function unfinished(store, today, current) {
  const waiting = (id) => {
    const sheet = store.sheets[id];
    return started(sheet) || (id === `daily ${today - 1}` && !sheet.done && sheet.opened === today - 1);
  };
  return Object.keys(store.sheets)
    .filter((id) => id !== current && id !== `daily ${today}` && address(id, today) !== null && waiting(id))
    .sort(newest(store.sheets));
}

/** A sheet counts for its own day if it was opened on that day, however late it is finished. */
export const counts = (sheet, day) => day !== null && sheet.done && sheet.opened === day;

/** Notes a finished sheet. The sample does not count. */
export function noteFinished(store, id) {
  store.finished = firstFive([...store.finished, id]);
}

/** The question about coming back belongs to the third, fourth and fifth finished sheet. */
export const asks = (store, id) => !store.quiet && store.finished.indexOf(id) >= 2;

/** Days in a row, ending today or, when today is still open, yesterday. */
export function streak(results, today) {
  let last = results[today] ? today : today - 1;
  let n = 0;
  while (results[last]) {
    n += 1;
    last -= 1;
  }
  return n;
}

/** Decides what an address shows: { open }, { open, late } or { wait }. */
export function choose(hash, today, seen) {
  const trial = hash.match(/^#practice-(\d{1,10})-([0-6])$/);
  if (trial && Number(trial[1]) < 2 ** 32) return { open: `practice ${Number(trial[1])} ${trial[2]}` };
  if (hash === "#sample") return { open: "tutorial" };
  const date = hash.match(/^#(\d{4})-(\d\d)-(\d\d)$/);
  if (!date && !seen) return { open: "tutorial" };
  if (today < FIRST_DAY) return { wait: true };
  if (!date) return { open: `daily ${today}` };
  const wanted = Date.UTC(date[1], date[2] - 1, date[3]) / DAY_MS;
  if (wanted >= FIRST_DAY && wanted <= today) return { open: `daily ${wanted}` };
  return { open: `daily ${today}`, missing: true };
}
