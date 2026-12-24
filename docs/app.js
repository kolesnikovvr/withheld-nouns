import { T } from "./text.en.js";
import { DAY_MS, FIRST_DAY, address, asks, choose, counts, dayOf, fit, merge, newSheet, noteFinished, read, streak, unfinished } from "./store.js";

const KEY = "withheld-nouns.v1";
const $ = (id) => document.getElementById(id);

// ---------- engine ----------
let wasm;
function ask(request) {
  const bytes = new TextEncoder().encode(request);
  const at = wasm.reserve(bytes.length);
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
  const size = wasm.call();
  const out = new Uint8Array(wasm.memory.buffer, wasm.answer(), size);
  return JSON.parse(new TextDecoder().decode(out));
}

// ---------- saved progress ----------
/** What is on the disk now, or null when storage is blocked. */
function disk() {
  try {
    return read(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}
let store = disk() ?? read(null);

/** Writes only what this tab changed, over whatever other tabs have written since. */
function save() {
  if (play) play.last = Date.now();
  const now = disk();
  if (!now) return;
  store = merge(now, store, play && id !== "tutorial" ? id : null);
  try {
    localStorage.setItem(KEY, JSON.stringify(store));
  } catch { /* full or blocked: play on without saving */ }
  // Another tab finished this very sheet: show that.
  if (play && id !== "tutorial" && store.sheets[id] !== play) resume();
  offerContinue();
}

/** Another tab wrote something: take it over. */
window.addEventListener("storage", (event) => {
  if (event.key !== KEY && event.key !== null) return;
  const now = disk();
  if (!now) return;
  store = merge(now, store, null);
  offerContinue();
  if (play?.done) drawTray();
  if (!play || id === "tutorial") return;
  const theirs = store.sheets[id];
  const marks = (sheet) => JSON.stringify({ ...sheet, time: 0, last: 0 });
  if (theirs && marks(theirs) !== marks(play)) resume();
  else store.sheets[id] = play;
});

const today = () => dayOf(new Date());
const weekday = (day) => (day + 3) % 7;

// ---------- game state ----------
let id, day, puzzle, play, selected, fresh, hintNow;

function open(request) {
  id = request;
  const [kind, arg] = id.split(" ");
  day = kind === "daily" ? Number(arg) : null;
  puzzle = ask(id);
  if (kind === "tutorial") delete store.sheets[id];
  document.documentElement.dataset.copy = day === null ? 0 : weekday(day);
  resume();
  if (kind === "tutorial") coach();
  save();
}

/** Shows the stored state of the current sheet. */
function resume() {
  play = store.sheets[id] = fit(store.sheets[id] ?? newSheet(today()), puzzle);
  selected = fresh = hintNow = null;
  slip();
  draw();
  if (play.done) finish(false);
}

/** Before the first sheet, or with a clock that says so. */
function wait() {
  id = day = puzzle = play = selected = null;
  document.documentElement.dataset.copy = weekday(FIRST_DAY);
  slip();
  $("notes").hidden = $("tray").hidden = true;
  $("paper").replaceChildren(
    el("div", { class: "meta" }, el("span", {}, T.waitIssue), el("span", {}, T.filedBy(T.waitOffice))),
    el("h2", { id: "title" }, T.waitTitle),
    el("p", {}, T.waitText(longDate(FIRST_DAY), longDate(today()))),
    el("div", { class: "row" }, button(T.replayTutorial, () => go("#sample"), "go"), button(T.practice, practiceDialog)));
  offerContinue();
}
const longDate = (d) => {
  const date = new Date(d * DAY_MS);
  const rest = date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
  return `${T.days[(((d + 3) % 7) + 7) % 7]} ${rest}`;
};

const inkedBar = (word) => Object.keys(play.ink).find((b) => play.ink[b] === word);
const isOff = (bar, word) => (play.off[bar] || []).includes(word);
function setOff(bar, word, off) {
  const list = (play.off[bar] || []).filter((w) => w !== word);
  if (off) list.push(word);
  play.off[bar] = list;
  if (off && play.pencil[bar] === word) delete play.pencil[bar];
}
const pairs = (bars, words) => bars.flatMap((b) => words(b).map((w) => `${b}:${w}`)).join(",");
const inkList = () => pairs(Object.keys(play.ink), (b) => [play.ink[b]]);
const offList = () => pairs(Object.keys(play.off), (b) => play.off[b]);

// ---------- drawing ----------
function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else if (key === "class") node.className = value;
    else if (value === true) node.setAttribute(key, "");
    else if (value !== false && value != null) node.setAttribute(key, value);
  }
  node.append(...children.filter((c) => c != null));
  return node;
}
const button = (label, onclick, cls) => el("button", { type: "button", onclick, class: cls || "" }, label);

function barNode(b) {
  const bar = puzzle.bars[b];
  const num = el("span", { class: "num", "aria-hidden": "true" }, String(b + 1));
  if (b in play.ink) {
    const word = el("span", { class: fresh === b ? "word fresh" : "word" }, puzzle.words[play.ink[b]].text);
    return el("span", { class: "keep" }, num, word);
  }
  const pencil = b in play.pencil ? puzzle.words[play.pencil[b]].text : "";
  const strip = el("span", { class: "strip" }, pencil);
  for (const at of bar.tails) {
    const hook = el("i", { class: "tail" });
    hook.style.setProperty("--at", at);
    strip.append(hook);
  }
  strip.style.setProperty("--w", bar.width);
  const look = hintNow && hintNow.bars.includes(b) ? " look" : "";
  return el("button", {
    type: "button",
    class: `bar${look}`,
    "data-bar": b,
    "aria-pressed": String(selected === b),
    "aria-label": T.barLabel(b + 1, T.classes[bar.class], bar.width, bar.tails, pencil),
    onclick: () => select(selected === b ? null : b),
  }, num, strip);
}

function line(pieces) {
  const p = el("p");
  pieces.forEach((piece, i) => {
    if (typeof piece === "number") {
      // Keep a following comma or full stop on the same line as the bar.
      const next = pieces[i + 1];
      const mark = typeof next === "string" ? next.match(/^[^\s\w]+/) : null;
      p.append(el("span", { class: "keep" }, barNode(piece), mark ? mark[0] : null));
    } else {
      p.append(i > 0 ? piece.replace(/^[^\s\w]+/, "") : piece);
    }
  });
  return p;
}

function issue() {
  if (day !== null) {
    return `${T.issue(day - FIRST_DAY + 1)}, ${longDate(day)} (${T.copies[weekday(day)]})`;
  }
  return id === "tutorial" ? T.tutorialIssue : T.practiceIssue;
}

const draw = () => keepFocus(drawAll);
function drawAll() {
  const parts = puzzle.sections.map((pieces, s) =>
    el("section", { class: "part" },
      el("span", { class: "letter" }, T.sections[s]),
      el("div", {}, el("h3", {}, puzzle.heads[s]), line(pieces))));
  const closing = line(puzzle.closing);
  closing.className = "closing";
  $("paper").replaceChildren(
    el("div", { class: "meta" }, el("span", {}, issue()), el("span", {}, T.filedBy(puzzle.office))),
    el("h2", { id: "title" }, puzzle.title),
    ...parts, closing,
    ...(play.done ? [el("div", { class: "stamp" }, T.stamp)] : []));

  $("notes").hidden = false;
  $("note-list").replaceChildren(...puzzle.notes.map((note, i) =>
    el("li", { class: hintNow && hintNow.note === i ? "look" : "" },
      el("label", {},
        el("input", { type: "checkbox", checked: play.ticks.includes(i), onchange: () => tick(i) }),
        el("span", {}, note.text)))));
  $("hint").hidden = play.done || id === "tutorial";
  drawTray();
  offerContinue();
  fresh = null;
}

function drawTray() {
  $("tray").hidden = false;
  $("tray").classList.toggle("working", selected !== null);
  $("drawer").replaceChildren(...(play.done ? question() : selected === null ? overview() : workOn(selected)));
}

/** One quiet line under a finished sheet. Nothing is sent: it is a plain link. */
function question() {
  if (!asks(store, id)) return [];
  const dismiss = () => {
    store.quiet = true;
    save();
    drawTray();
    $("slip").querySelector("button")?.focus({ preventScroll: true });
  };
  return [el("div", { class: "ask" },
    el("p", {}, `${T.ask} `, el("a", { href: "https://github.com/kolesnikovvr/withheld-nouns/issues/1", target: "_blank", rel: "noopener" }, T.askLink)),
    el("p", {}, T.askNote),
    button(T.askNever, dismiss))];
}

function overview() {
  const kinds = T.classes.map((name, c) => {
    const cards = puzzle.words.map((w, i) => [w, i]).filter(([w]) => w.class === c);
    if (!cards.length) return null;
    return el("div", {},
      el("h3", {}, name),
      el("p", {}, T.spare(puzzle.spare[c])),
      el("ul", {}, ...cards.map(([w, i]) => {
        const at = inkedBar(i);
        return el("li", {}, el("span", { class: at ? "off" : "" }, w.text), at ? ` ${Number(at) + 1}` : "");
      })));
  });
  return [el("h2", {}, T.drawer), el("p", {}, T.drawerHelp), el("div", { class: "kinds" }, ...kinds)];
}

function workOn(b) {
  const bar = puzzle.bars[b];
  const cards = puzzle.words.map((w, i) => [w.text, i]).filter(([, i]) => puzzle.words[i].class === bar.class);
  const out = new Map(); // reason: cards that are out of the question
  const items = [];
  for (const [text, w] of cards) {
    const at = inkedBar(w);
    const unfit = !bar.open.includes(w)
      ? text.length > bar.width ? T.tooLong : T.wrongTails
      : at ? T.usedAt(Number(at) + 1) : null;
    if (unfit) {
      out.set(unfit, [...(out.get(unfit) || []), text]);
      continue;
    }
    const off = isOff(b, w);
    const pick = el("button", {
      type: "button", class: "pick", "data-key": `p${w}`,
      "aria-pressed": String(play.pencil[b] === w), "aria-label": T.pencil(text),
      onclick: () => pencil(b, w),
    }, el("span", {}, text), el("small", {}, T.letters(text.length)));
    const strike = el("button", {
      type: "button", class: "strike", "data-key": `x${w}`,
      "aria-label": off ? T.uncross(text) : T.cross(text),
      onclick: () => { setOff(b, w, !off); save(); draw(); },
    }, off ? "+" : "×");
    items.push(el("li", { class: off ? "off" : "" }, pick, strike));
  }
  const chosen = play.pencil[b];
  const go = el("button", {
    type: "button", class: "go", "data-key": "ink", disabled: chosen === undefined, onclick: () => ink(b),
  }, chosen === undefined ? T.inkFirst : T.inkWord(puzzle.words[chosen].text));
  return [
    el("div", { class: "head" },
      el("div", {}, el("h2", {}, T.bar(b + 1, T.classes[bar.class])), el("p", {}, T.tape(bar.width, bar.tails))),
      button(T.close, () => select(null))),
    // Beside the cards on a phone; a wide window shows the full list next to them anyway.
    el("div", { class: "near", tabindex: "0", role: "region", "aria-label": T.near },
      el("ul", {}, ...near(b).map((i) => el("li", { class: play.ticks.includes(i) ? "off" : "" }, puzzle.notes[i].text)))),
    el("ul", { class: "cards" }, ...items),
    ...(out.size ? [el("p", { class: "out" }, [...out].map(([why, list]) => `${why}: ${list.join(", ")}.`).join(" "))] : []),
    go,
  ];
}

/** Notes that openly name this bar, one of its cards or its section, and all reading notes. */
function near(b) {
  const bar = puzzle.bars[b];
  const names = (n) => n.bars.includes(b) || n.words.some((w) => bar.open.includes(w)) || (!n.words.length && n.section === bar.section);
  return puzzle.notes.map((_, i) => i).filter((i) => puzzle.notes[i].read || names(puzzle.notes[i]));
}

/** Redraws replace nodes, so put the keyboard focus back where it was. */
function keepFocus(action) {
  const old = document.activeElement;
  const find = old?.dataset?.key ? `[data-key="${old.dataset.key}"]` : old?.dataset?.bar ? `[data-bar="${old.dataset.bar}"]` : null;
  action();
  if (find && document.activeElement === document.body) document.querySelector(find)?.focus({ preventScroll: true });
}

// ---------- actions ----------
function select(b) {
  if (play.done || (b !== null && b in play.ink)) return;
  selected = b;
  if (id !== "tutorial") slip();
  hintNow = null;
  draw();
  if (b !== null) uncover(b);
}
/** On a phone the cards cover the lower half: move the chosen bar out from under them. */
function uncover(b) {
  const bar = document.querySelector(`[data-bar="${b}"]`).getBoundingClientRect();
  const tray = $("tray").getBoundingClientRect();
  if (tray.left < bar.right && bar.bottom > tray.top - 12) window.scrollBy(0, bar.bottom - tray.top + 60);
}
function tick(i) {
  play.ticks = play.ticks.includes(i) ? play.ticks.filter((t) => t !== i) : [...play.ticks, i];
  save();
}
function pencil(b, w) {
  if (play.pencil[b] === w) delete play.pencil[b];
  else {
    setOff(b, w, false);
    play.pencil[b] = w;
  }
  save();
  draw();
}
function ink(b) {
  const w = play.pencil[b];
  if (w === undefined) return;
  const text = puzzle.words[w].text;
  hintNow = null;
  if (puzzle.bars[b].answer !== w) {
    const { note } = ask(`why|${id}|${inkList()}|${b}:${w}`);
    play.slips += 1;
    play.marks[b] = "slip";
    setOff(b, w, true);
    slip([T.returned(b + 1, text), note === null ? T.returnedFar : T.returnedNote(puzzle.notes[note].text)]);
    save();
    draw();
    return;
  }
  play.ink[b] = w;
  delete play.pencil[b];
  for (const other of Object.keys(play.pencil)) if (play.pencil[other] === w) delete play.pencil[other];
  fresh = b;
  selected = null;
  play.done = Object.keys(play.ink).length === puzzle.bars.length;
  slip([T.inked(b + 1, text)]);
  draw();
  if (play.done) finish(true);
  else {
    if (id === "tutorial") coach();
    document.querySelector(".bar")?.focus({ preventScroll: true });
  }
  save();
}

/** The message area above the cards. */
function slip(lines = [], actions = []) {
  $("slip").replaceChildren(...lines.map((l) => el("p", {}, l)), ...(actions.length ? [el("div", { class: "row" }, ...actions)] : []));
}

function hint() {
  const h = ask(`hint|${id}|${inkList()}|${offList()}`);
  if (h.type === "done") return;
  // Asking again before anything has changed is the same hint, so it is free.
  const state = `${inkList()}|${offList()}`;
  const again = play.hintAt === state;
  if (!again) play.hints += 1;
  play.hintAt = state;
  selected = null;
  if (h.type === "cross") {
    setOff(h.bar, h.word, false);
    hintNow = { note: null, bars: [h.bar] };
    slip([T.hintCrossed(h.bar + 1, puzzle.words[h.word].text)]);
  } else {
    hintNow = h;
    for (const b of h.bars) play.marks[b] ??= "hint";
    const first = h.note === null ? T.hintBars(h.bars.map((b) => b + 1)) : T.hintNote(puzzle.notes[h.note].text);
    const apply = () => {
      if (h.place) {
        setOff(h.place[0], h.place[1], false);
        play.pencil[h.place[0]] = h.place[1];
        selected = h.place[0];
      } else for (const [b, w] of h.gone) setOff(b, w, true);
      hintNow = null;
      slip();
      save();
      draw();
    };
    const explain = () => {
      slip([first, h.why, h.result].filter(Boolean), [button(h.place ? T.applyPencil : T.apply, apply, "go")]);
      $("slip").querySelector("button").focus({ preventScroll: true });
    };
    if (again) explain();
    else slip([first], [button(T.explain, explain)]);
  }
  save();
  draw();
}

function coach() {
  if (play.done) return;
  slip([T.coach[Object.keys(play.ink).length]], [button(T.skip, goToday)]);
  drawTray();
}

const clock = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

function finish(now) {
  if (id === "tutorial") {
    store.seen = true;
    slip([T.coachDone], [button(T.openToday, goToday, "go")]);
  } else {
    if (now) noteFinished(store, id);
    const own = counts(play, day);
    if (own) store.results[day] = true;
    const lines = [T.doneTitle(puzzle.bars.length), T.result(clock(play.time), play.slips, play.hints)];
    const late = day !== null && day !== today();
    const days = own ? streak(store.results, today()) : 0;
    if (days) lines.push(T.streak(days, late));
    const actions = day !== null
      ? [button(T.share, share, "go"), button(T.practice, practiceDialog)]
      : [button(T.another, () => newPractice(puzzle.level), "go")];
    if (late) actions.push(button(T.openToday, goToday));
    slip(lines, actions);
  }
  drawTray();
  save();
  if (now) $("slip").querySelector("button")?.focus({ preventScroll: true });
}

function shareText() {
  const marks = puzzle.bars.map((_, b) => T.shareKey[play.marks[b] || "clean"]).join("");
  const local = ["localhost", "127.0.0.1"].includes(location.hostname);
  return [
    T.shareHead(day - FIRST_DAY + 1, T.days[weekday(day)], T.copies[weekday(day)]),
    marks,
    T.result(clock(play.time), play.slips, play.hints),
    local ? null : location.origin + location.pathname,
  ].filter(Boolean).join("\n");
}
async function share(event) {
  const text = shareText();
  try {
    await navigator.clipboard.writeText(text);
    event.target.textContent = T.shared;
  } catch {
    const box = el("textarea", { rows: "5", readonly: true, "aria-label": T.shareFallback }, text);
    $("slip").append(el("p", {}, T.shareFallback), box);
    box.focus();
    box.select();
  }
}

// ---------- moving between sheets ----------
function go(hash) {
  if (location.hash === hash) route();
  else location.hash = hash;
}
function goToday() {
  store.seen = true;
  save();
  if (location.hash) go("#");
  else route();
}
const newPractice = (level) => go(`#practice-${crypto.getRandomValues(new Uint32Array(1))[0]}-${level}`);

function route() {
  const to = choose(location.hash, today(), store.seen);
  if (to.wait) return wait();
  open(to.open);
  if (to.missing) {
    slip([T.notYet]);
    drawTray();
  }
}

function dialog(title, ...content) {
  $("dialog").replaceChildren(el("h2", { id: "dialog-title" }, title), ...content,
    button(T.close, () => $("dialog").close()));
  $("dialog").showModal();
}
function practiceDialog() {
  const pick = (level) => () => {
    $("dialog").close();
    newPractice(level);
  };
  dialog(T.practiceTitle, el("p", {}, T.practiceHelp),
    el("p", { class: "row" }, ...T.levels.map(([name, level]) => button(name, pick(level)))));
}

/** The way back to sheets that were left unfinished. */
const waiting = () => unfinished(store, today(), id);
function offerContinue() {
  $("continue").hidden = waiting().length === 0;
}
function continueDialog() {
  const items = waiting().slice(0, 20).map((other) => {
    const sheet = ask(other);
    const [kind, number] = other.split(" ");
    const name = kind === "daily" ? `${T.issue(number - FIRST_DAY + 1)}, ${longDate(Number(number))}` : T.practiceIssue;
    const inked = Object.keys(fit(store.sheets[other], sheet).ink).length;
    const open = () => {
      $("dialog").close();
      go(address(other, today()));
    };
    return el("li", {}, el("button", { type: "button", onclick: open },
      el("span", {}, sheet.title), el("small", {}, T.progress(name, inked, sheet.bars.length))));
  });
  if (!items.length) return offerContinue();
  dialog(T.continueTitle, el("ul", { class: "sheets" }, ...items));
}
function rulesDialog() {
  const sample = () => {
    $("dialog").close();
    go("#sample");
  };
  dialog(T.rulesTitle, el("ul", {}, ...T.rulesList.map((r) => el("li", {}, r))),
    el("p", {}, T.rulesStreak), el("p", {}, T.rulesKeys), el("p", {}, button(T.replayTutorial, sample)));
}

document.addEventListener("keydown", (event) => {
  if (!puzzle || $("dialog").open || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.target.tagName === "TEXTAREA") return;
  const n = Number(event.key);
  if (n >= 1 && n <= puzzle.bars.length && !(n - 1 in play.ink)) {
    select(n - 1);
    document.querySelector("#drawer .pick:enabled")?.focus({ preventScroll: true });
  } else if (event.key === "Escape" && selected !== null) {
    const back = selected;
    select(null);
    document.querySelector(`[data-bar="${back}"]`)?.focus();
  }
});
setInterval(() => {
  if (!play || play.done || document.hidden) return;
  play.time += 1;
  if (play.time % 5 === 0) save();
}, 1000);

$("continue").textContent = T.continue;
$("today").textContent = T.today;
$("practice").textContent = T.practice;
$("rules").textContent = T.rules;
$("notes-title").textContent = T.notes;
$("hint").textContent = T.hint;
$("continue").addEventListener("click", continueDialog);
$("today").addEventListener("click", goToday);
$("practice").addEventListener("click", practiceDialog);
$("rules").addEventListener("click", rulesDialog);
$("hint").addEventListener("click", hint);
window.addEventListener("hashchange", route);

try {
  const file = await fetch("withheld_nouns.wasm");
  wasm = (await WebAssembly.instantiate(await file.arrayBuffer())).instance.exports;
  route();
} catch (error) {
  console.error(error);
  $("paper").textContent = T.broken;
}
