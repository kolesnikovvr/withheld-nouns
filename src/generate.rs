//! Generator version 1. Frozen: a change here changes past days, so a later version
//! needs its own module and a start date (see DESIGN.md).

use crate::puzzle::{Bar, Core, Note, Trait, Word, KINDS};
use crate::rng::Rng;
use crate::solve::{cost, must_read, note_removes, solve, State};
use crate::text::{fill, tails, Doc, Text};

/// 25 December 2026, issue number 1, in days since 1 January 1970.
pub const FIRST_DAY: i64 = 20_812;
const SALT: u64 = 0x5749_5448_4845_4c44;
/// Cards of each class that a day may draw from. Neighbouring days share none.
const WINDOW: usize = 14;
const ATTEMPTS: usize = 2000;

/// A piece of the printed sheet.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Bar(usize),
}

pub struct Sheet {
    pub title: String,
    pub office: String,
    pub heads: Vec<String>,
    pub sections: Vec<Vec<Piece>>,
    pub closing: Vec<Piece>,
}

pub struct Puzzle {
    pub level: usize,
    pub sheet: Sheet,
    pub core: Core,
    pub cost: u32,
}

/// Bars, spare cards and wanted effort for each level, Monday to Sunday.
const LEVELS: [(usize, usize, u32); 7] = [
    (6, 1, 24),
    (7, 1, 30),
    (8, 1, 36),
    (8, 2, 42),
    (9, 2, 48),
    (9, 3, 54),
    (9, 4, 60),
];

/// How often each kind of note is tried: on Monday, on Sunday.
const WEIGHTS: [(usize, usize); KINDS] = [
    (6, 1),
    (6, 4),
    (7, 6),
    (6, 6),
    (7, 6),
    (3, 3),
    (5, 2),
    (7, 8),
    (4, 5),
    (4, 5),
    (4, 4),
    (2, 7),
    (0, 7),
    (7, 7),
    (6, 5),
    (5, 9),
    (5, 7),
    (4, 7),
    (7, 6),
];

enum Token {
    Text(String),
    Slot(usize),
    /// Class and which one in reading order.
    Again(usize, usize),
}

fn tokens(template: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((name, tail)) = after.split_once(']') else {
            break;
        };
        out.push(Token::Text(before.to_string()));
        let bare = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let class = match bare {
            "who" => 0,
            "what" => 1,
            _ => 2,
        };
        out.push(match name[bare.len()..].parse::<usize>() {
            Ok(n) => Token::Again(class, n - 1),
            Err(_) => Token::Slot(class),
        });
        rest = tail;
    }
    out.push(Token::Text(rest.to_string()));
    out
}

/// What each slot of the document shows.
#[derive(Clone)]
enum Shown {
    Bar(usize),
    Plain(String),
}

fn render(
    parts: &[Token],
    slots: &[(usize, usize)],
    shown: &[Shown],
    next: &mut usize,
) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut text = String::new();
    for part in parts {
        let slot = match part {
            Token::Text(t) => {
                text.push_str(t);
                continue;
            }
            Token::Slot(_) => {
                *next += 1;
                *next - 1
            }
            Token::Again(class, n) => {
                let mut same = (0..slots.len()).filter(|&i| slots[i].1 == *class);
                same.nth(*n).expect("closing line names a missing slot")
            }
        };
        match &shown[slot] {
            Shown::Plain(word) => text.push_str(word),
            Shown::Bar(b) => {
                out.push(Piece::Text(std::mem::take(&mut text)));
                out.push(Piece::Bar(*b));
            }
        }
    }
    out.push(Piece::Text(text));
    out.retain(|p| *p != Piece::Text(String::new()));
    out
}

/// Every true note about the solution, grouped by kind.
fn true_notes(core: &Core, rng: &mut Rng) -> Vec<Vec<Note>> {
    let mut out: Vec<Vec<Note>> = vec![Vec::new(); KINDS];
    let under = core.answers();
    let n = core.bars.len();
    let mut offer = |note: Note| {
        if core.holds(&note, &under) {
            out[note.kind()].push(note);
        }
    };
    for &w in &under {
        for s in 0..3 {
            offer(Note::Section { w, s });
            offer(Note::NotSection { w, s });
        }
    }
    for x in 0..n {
        for y in 0..n {
            if x == y {
                continue;
            }
            let (a, b) = (under[x], under[y]);
            if core.bars[x].class == core.bars[y].class && core.fits(y, a) {
                let (x, y) = (x.min(y), x.max(y));
                offer(Note::EitherBar { w: a, x, y });
            }
            offer(Note::Before { a, b });
            offer(Note::Alpha { x, y });
            offer(Note::Longer { x, y });
            if x < y {
                // The order of the two words must not give their order on the page away.
                let (a, b) = if rng.below(2) == 0 { (a, b) } else { (b, a) };
                offer(Note::Together { a, b });
                offer(Note::Apart { a, b });
                offer(Note::Neighbours { a, b });
                offer(Note::SameLength { x, y });
                offer(Note::SameInitial { x, y });
            }
        }
    }
    let told = |x: usize| core.bars[x].told.is_some();
    for x in (0..n).filter(|&x| told(x)) {
        for w in 0..core.words.len() {
            if core.fits(x, w) {
                offer(Note::ToldNot { w, x });
            }
        }
        for y in (0..n).filter(|&y| y != x && told(y)) {
            offer(Note::ToldAlpha { x, y });
            offer(Note::ToldLonger { x, y });
            if x < y {
                offer(Note::ToldSameLength { x, y });
            }
            // The true bar may be named first or second.
            let (w, first) = (under[x], rng.below(2) == 0);
            if core.fits(y, w) {
                let (x, y) = if first { (x, y) } else { (y, x) };
                offer(Note::ToldEither { w, x, y });
            }
        }
    }
    let traits = ['a', 'e', 'i', 'o', 'r', 't'].map(Trait::Letter);
    for s in 0..3 {
        let total = core.bars.iter().filter(|b| b.section == s).count();
        for what in traits.into_iter().chain([Trait::Double]) {
            for hits in 0..=total {
                if total > 2 || (total == 2 && hits < 2) {
                    offer(Note::Count { s, what, n: hits });
                }
            }
        }
    }
    for x in (0..n).filter(|&x| told(x)) {
        for what in traits.into_iter().chain([Trait::Double]) {
            for yes in [true, false] {
                offer(Note::ToldTrait { x, what, yes });
            }
        }
    }
    for _ in 0..60 {
        let (x, y) = (rng.below(n), rng.below(n));
        let (a, b) = (rng.below(core.words.len()), rng.below(core.words.len()));
        if x != y && a != b && core.fits(x, a) && core.fits(y, b) {
            offer(Note::OneOfTwo { x, a, y, b });
        }
    }
    out
}

/// Does the note place a word by itself, before any thinking?
fn is_direct(core: &Core, note: &Note) -> bool {
    let start = State::new(core);
    let mut st = start.clone();
    for (b, w) in note_removes(core, &start, note) {
        st.open[b] &= !(1 << w);
    }
    let lonely = |st: &State, b: usize| st.open[b].count_ones() == 1;
    (0..core.bars.len()).any(|b| lonely(&st, b) && !lonely(&start, b))
}

fn add_notes(core: &mut Core, level: usize, rng: &mut Rng) -> bool {
    let mut pool = true_notes(core, rng);
    let weights: Vec<usize> = (WEIGHTS.iter())
        .map(|&(easy, hard)| (easy * (6 - level) + hard * level).max(level.min(1)))
        .collect();
    let total: usize = weights.iter().sum();
    let mut direct_left = [2, 1, 0, 0, 0, 0, 0][level];
    let mut left = solve(core).0.left();
    for _ in 0..150 {
        let mut pick = rng.below(total);
        let mut kind = 0;
        while pick >= weights[kind] {
            pick -= weights[kind];
            kind += 1;
        }
        let already = core.notes.iter().filter(|n| n.kind() == kind).count();
        if already >= 2 || pool[kind].is_empty() {
            continue;
        }
        let i = rng.below(pool[kind].len());
        let note = pool[kind].swap_remove(i);
        let direct = is_direct(core, &note);
        if direct && direct_left == 0 {
            continue;
        }
        core.notes.push(note);
        let (st, _) = solve(core);
        if st.solved() {
            // Drop every note the solution does not need.
            let mut i = 0;
            while i < core.notes.len() {
                let note = core.notes.remove(i);
                if !solve(core).0.solved() {
                    core.notes.insert(i, note);
                    i += 1;
                }
            }
            rng.shuffle(&mut core.notes);
            return true;
        }
        if st.left() < left {
            left = st.left();
            direct_left -= usize::from(direct);
        } else {
            core.notes.pop();
        }
    }
    false
}

/// `slots` lists (section, class) in reading order, `told` what the text says of each.
fn attempt(
    slots: &[(usize, usize)],
    told: &[Option<String>],
    window: &[Vec<String>; 3],
    level: usize,
    rng: &mut Rng,
) -> Option<(Core, Vec<Shown>)> {
    let (want, spares, _) = LEVELS[level];
    let mut hidden = vec![true; slots.len()];
    let mut order: Vec<usize> = (0..slots.len()).collect();
    rng.shuffle(&mut order);
    for i in order {
        let count =
            |f: &dyn Fn(usize) -> bool| (0..slots.len()).filter(|&j| hidden[j] && f(j)).count();
        let room = count(&|_| true) > want
            && count(&|j| slots[j].1 == slots[i].1) > 2
            && count(&|j| slots[j].0 == slots[i].0) > 1;
        if room {
            hidden[i] = false;
        }
    }
    let mut decks = window.clone();
    for deck in &mut decks {
        rng.shuffle(deck);
    }
    let mut core = Core {
        bars: Vec::new(),
        words: Vec::new(),
        notes: Vec::new(),
    };
    let mut shown = Vec::new();
    for (i, &(section, class)) in slots.iter().enumerate() {
        let word = decks[class].pop()?;
        if !hidden[i] {
            shown.push(Shown::Plain(word));
            continue;
        }
        shown.push(Shown::Bar(core.bars.len()));
        let slack = [0, 0, 1, 1, 2, 3][rng.below(6)];
        core.bars.push(Bar {
            class,
            section,
            width: (word.len() + slack).clamp(4, 11),
            tails: tails(&word),
            told: told[i].clone(),
            answer: core.words.len(),
        });
        core.words.push(Word { class, text: word });
    }
    let mut extra = [0; 3];
    while extra.iter().sum::<usize>() < spares {
        let class = rng.below(3);
        if extra[class] < 2 {
            extra[class] += 1;
            let text = decks[class].pop()?;
            core.words.push(Word { class, text });
        }
    }
    // Cards lie in the drawer alphabetically, so their order says nothing.
    let mut order: Vec<usize> = (0..core.words.len()).collect();
    order.sort_by_key(|&w| (core.words[w].class, core.words[w].text.clone()));
    for bar in &mut core.bars {
        bar.answer = order.iter().position(|&w| w == bar.answer)?;
    }
    core.words = order.iter().map(|&w| core.words[w].clone()).collect();

    let free = State::new(&core);
    let given = free.open.iter().filter(|o| o.count_ones() == 1).count();
    // The tape alone must leave real choices: about this many cards per bar, in tenths.
    let choices = free.left() as usize * 10 / want;
    if given > [2, 2, 2, 1, 1, 1, 1][level] || choices < [18, 19, 20, 21, 22, 23, 24][level] {
        return None;
    }
    add_notes(&mut core, level, rng).then_some((core, shown))
}

struct Choice<'a> {
    doc: &'a Doc,
    /// The first or the second wording, for the whole sheet: descriptions rely on it.
    wording: usize,
    window: [Vec<String>; 3],
    level: usize,
}

fn build(text: &Text, choice: Choice, rng: &mut Rng) -> Puzzle {
    let Choice {
        doc,
        wording,
        window,
        level,
    } = choice;
    let number = (3 + rng.below(17)).to_string();
    let half = ["am", "pm"][rng.below(2)];
    let time = format!("{}:{}0 {half}", 1 + rng.below(11), rng.below(6));
    let values = [("n", number.as_str()), ("time", time.as_str())];
    let parts: Vec<Vec<Token>> = (0..3)
        .map(|s| tokens(&fill(&doc.sections[s][wording], &values)))
        .collect();
    let closing = tokens(&doc.closing[wording]);
    let mut slots = Vec::new();
    for (s, part) in parts.iter().enumerate() {
        for token in part {
            if let Token::Slot(class) = token {
                slots.push((s, *class));
            }
        }
    }

    let told: Vec<Option<String>> = (0..3)
        .flat_map(|s| doc.told[s][wording].iter())
        .map(|d| (d != "-").then(|| d.clone()))
        .collect();

    let target = LEVELS[level].2;
    let mut best: Option<(u32, u32, Core, Vec<Shown>)> = None;
    let mut tries = 0;
    while tries < ATTEMPTS || best.is_none() {
        tries += 1;
        let Some((core, shown)) = attempt(&slots, &told, &window, level, rng) else {
            continue;
        };
        let effort: u32 = solve(&core).1.iter().map(|s| cost(&core, s)).sum();
        let crowd = core.notes.len().saturating_sub(7) as u32;
        let reading = core.notes.iter().filter(|n| !n.told().is_empty()).count();
        let mut shy = 6 * 2_u32.saturating_sub(reading as u32);
        // Two bars with tails make the tape worth looking at.
        let tailed = core.bars.iter().filter(|b| b.tails != 0).count();
        shy += 5 * 2_u32.saturating_sub(tailed as u32);
        let score = effort.abs_diff(target) + 4 * crowd + shy;
        // Every sheet needs its text: without some reading note it would be ambiguous.
        if best.as_ref().is_none_or(|b| score < b.0) && must_read(&core) {
            best = Some((score, effort, core, shown));
        }
    }
    let (_, effort, core, shown) = best.expect("the loop ends only with a puzzle");
    let mut next = 0;
    let sections = (parts.iter())
        .map(|p| render(p, &slots, &shown, &mut next))
        .collect();
    let sheet = Sheet {
        title: doc.titles[wording].clone(),
        office: text.offices[rng.below(text.offices.len())].clone(),
        heads: doc.heads.clone(),
        sections,
        closing: render(&closing, &slots, &shown, &mut next),
    };
    Puzzle {
        level,
        sheet,
        core,
        cost: effort,
    }
}

/// Cards for a day, minus words the printed text already uses.
fn window(text: &Text, doc: &Doc, start: usize) -> [Vec<String>; 3] {
    let mut lines = [doc.sections.concat(), doc.told.concat().concat()].concat();
    lines.extend(doc.closing.iter().chain(&doc.titles).cloned());
    let printed = lines.join(" ").to_lowercase();
    let taken: Vec<&str> = printed.split(|c: char| !c.is_alphabetic()).collect();
    [0, 1, 2].map(|class| {
        let mut deck = text.words[class].clone();
        Rng::new(SALT + class as u64).shuffle(&mut deck);
        let cards = (0..WINDOW).map(|i| deck[(start * WINDOW + i) % deck.len()].clone());
        cards.filter(|w| !taken.contains(&w.as_str())).collect()
    })
}

/// Monday is 0.
pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

pub fn daily(text: &Text, day: i64) -> Puzzle {
    let mut order: Vec<usize> = (0..text.docs.len()).collect();
    Rng::new(SALT).shuffle(&mut order);
    let index = (day - FIRST_DAY).rem_euclid(1 << 40) as usize;
    let doc = &text.docs[order[index % order.len()]];
    let round = index / order.len() % 2;
    let choice = Choice {
        doc,
        wording: round,
        window: window(text, doc, index),
        level: weekday(day),
    };
    build(text, choice, &mut Rng::new(SALT ^ (day as u64) << 8))
}

pub fn practice(text: &Text, seed: u32, level: usize) -> Puzzle {
    let mut rng = Rng::new(SALT ^ u64::from(seed) << 32 ^ (level as u64 + 1) << 4);
    let doc = &text.docs[rng.below(text.docs.len())];
    let choice = Choice {
        doc,
        wording: rng.below(2),
        window: window(text, doc, rng.below(1000)),
        level: level.min(6),
    };
    build(text, choice, &mut rng)
}

pub fn tutorial(text: &Text) -> Puzzle {
    let field = |key: &str| text.tutorial.fields[key].as_str();
    let names: Vec<&str> = field("words").split(' ').collect();
    let widths = field("widths").split(' ').map(|w| w.parse().unwrap_or(9));
    let told: Vec<&str> = field("told").split(" | ").collect();
    let words: Vec<Word> = (names.iter())
        .map(|w| Word {
            class: 1,
            text: w.to_string(),
        })
        .collect();
    let bars: Vec<Bar> = widths
        .enumerate()
        .map(|(i, width)| Bar {
            class: 1,
            section: 0,
            width,
            tails: tails(names[i]),
            told: Some(told[i].to_string()),
            answer: i,
        })
        .collect();
    let slots: Vec<(usize, usize)> = bars.iter().map(|b| (0, b.class)).collect();
    let shown: Vec<Shown> = (0..bars.len()).map(Shown::Bar).collect();
    let mut next = 0;
    let body = render(&tokens(field("text")), &slots, &shown, &mut next);
    let closing = render(&tokens(field("closing")), &slots, &shown, &mut next);
    Puzzle {
        level: 0,
        sheet: Sheet {
            title: field("title").to_string(),
            office: field("office").to_string(),
            heads: vec![field("heading").to_string()],
            sections: vec![body],
            closing,
        },
        core: Core {
            bars,
            words,
            notes: vec![Note::ToldNot { w: 2, x: 3 }],
        },
        cost: 0,
    }
}
