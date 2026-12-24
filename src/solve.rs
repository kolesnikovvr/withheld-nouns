//! A solver that only does what a person can do with a pencil, one step at a time,
//! and a separate brute-force counter that checks it.

use crate::puzzle::{Core, Note};
use crate::text::{fill, Text};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// For each bar, a bit per word that is still possible.
    pub open: Vec<u32>,
    pub placed: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// One word left for the bar.
    Only,
    /// One bar left for a word that has to be used.
    Home,
    Note(usize),
    /// Some bars share exactly as many words between them.
    GroupBars(Vec<usize>, u32),
    /// Some used words share exactly as many bars between them.
    GroupWords(Vec<usize>, u32),
}

#[derive(Clone, Debug)]
pub struct Step {
    pub reason: Reason,
    pub place: Option<(usize, usize)>,
    /// (bar, word) pairs that this step rules out.
    pub gone: Vec<(usize, usize)>,
}

fn bits(mask: u32) -> impl Iterator<Item = usize> {
    (0..32).filter(move |i| mask >> i & 1 == 1)
}

impl State {
    /// What the tape alone tells.
    pub fn new(core: &Core) -> State {
        let open = (0..core.bars.len())
            .map(|b| {
                (0..core.words.len())
                    .filter(|&w| core.fits(b, w))
                    .fold(0, |m, w| m | 1 << w)
            })
            .collect();
        State {
            open,
            placed: vec![false; core.bars.len()],
        }
    }

    pub fn place(&mut self, bar: usize, word: usize) {
        for open in &mut self.open {
            *open &= !(1 << word);
        }
        self.open[bar] = 1 << word;
        self.placed[bar] = true;
    }

    pub fn apply(&mut self, step: &Step) {
        for &(b, w) in &step.gone {
            self.open[b] &= !(1 << w);
        }
        if let Some((b, w)) = step.place {
            self.place(b, w);
        }
    }

    pub fn left(&self) -> u32 {
        self.open.iter().map(|o| o.count_ones()).sum()
    }

    pub fn solved(&self) -> bool {
        self.placed.iter().all(|&p| p)
    }

    fn bars_for(&self, word: usize) -> Vec<usize> {
        (0..self.open.len())
            .filter(|&b| self.open[b] >> word & 1 == 1)
            .collect()
    }
}

/// Words that must be in the document: named by a note, or in a drawer without spares.
fn used(core: &Core) -> u32 {
    let mut mask = 0;
    for (w, word) in core.words.iter().enumerate() {
        if core.spare(word.class) == 0 {
            mask |= 1 << w;
        }
    }
    for w in core.notes.iter().flat_map(Note::names) {
        mask |= 1 << w;
    }
    mask
}

/// Everything one note rules out in the current state.
pub fn note_removes(core: &Core, st: &State, note: &Note) -> Vec<(usize, usize)> {
    let mut gone = Vec::new();
    // Compares what is under two bars.
    let mut by_bars = |x: usize, y: usize, ok: &dyn Fn(&str, &str) -> bool| {
        let text = |w: usize| core.words[w].text.as_str();
        for a in bits(st.open[x]) {
            if !bits(st.open[y]).any(|b| b != a && ok(text(a), text(b))) {
                gone.push((x, a));
            }
        }
        for b in bits(st.open[y]) {
            if !bits(st.open[x]).any(|a| a != b && ok(text(a), text(b))) {
                gone.push((y, b));
            }
        }
    };
    // Compares where two words are.
    let by_words = |a: usize, b: usize, ok: &dyn Fn(usize, usize) -> bool| {
        let (pa, pb) = (st.bars_for(a), st.bars_for(b));
        let mut gone = Vec::new();
        for &p in &pa {
            if !pb.iter().any(|&q| p != q && ok(p, q)) {
                gone.push((p, a));
            }
        }
        for &q in &pb {
            if !pa.iter().any(|&p| p != q && ok(p, q)) {
                gone.push((q, b));
            }
        }
        gone
    };
    let section = |x: usize| core.bars[x].section;
    let only_bars = |w: usize, ok: &dyn Fn(usize) -> bool| -> Vec<(usize, usize)> {
        let bars = st.bars_for(w).into_iter();
        bars.filter(|&x| !ok(x)).map(|x| (x, w)).collect()
    };
    match note.plain() {
        Note::Section { w, s } => return only_bars(w, &|x| section(x) == s),
        Note::NotSection { w, s } => return only_bars(w, &|x| section(x) != s),
        Note::EitherBar { w, x, y } => return only_bars(w, &|p| p == x || p == y),
        Note::Together { a, b } => return by_words(a, b, &|p, q| section(p) == section(q)),
        Note::Apart { a, b } => return by_words(a, b, &|p, q| section(p) != section(q)),
        Note::Before { a, b } => return by_words(a, b, &|p, q| p < q),
        Note::Neighbours { a, b } => return by_words(a, b, &|p, q| p.abs_diff(q) == 1),
        Note::Alpha { x, y } => by_bars(x, y, &|a, b| a < b),
        Note::Longer { x, y } => by_bars(x, y, &|a, b| a.len() > b.len()),
        Note::SameLength { x, y } => by_bars(x, y, &|a, b| a.len() == b.len()),
        Note::SameInitial { x, y } => {
            by_bars(x, y, &|a, b| a.as_bytes()[0] == b.as_bytes()[0]);
        }
        Note::Count { s, what, n } => {
            let fits = |w: usize| what.fits(&core.words[w].text);
            let mut sure = 0;
            let mut unsure = Vec::new();
            for x in (0..core.bars.len()).filter(|&x| section(x) == s) {
                let yes = bits(st.open[x]).filter(|&w| fits(w)).count();
                if yes == st.open[x].count_ones() as usize {
                    sure += 1;
                } else if yes > 0 {
                    unsure.push(x);
                }
            }
            let drop_yes = sure == n;
            if drop_yes || sure + unsure.len() == n {
                for x in unsure {
                    gone.extend(
                        bits(st.open[x])
                            .filter(|&w| fits(w) == drop_yes)
                            .map(|w| (x, w)),
                    );
                }
            }
        }
        Note::OneOfTwo { x, a, y, b } => {
            // Some(true) settled as true, Some(false) settled as false.
            let status = |bar: usize, word: usize| {
                let mask = 1 << word;
                if st.open[bar] & mask == 0 {
                    Some(false)
                } else if st.open[bar] == mask {
                    Some(true)
                } else {
                    None
                }
            };
            let mut force = |bar: usize, word: usize, truth: bool| {
                gone.extend(
                    bits(st.open[bar])
                        .filter(|&w| (w == word) != truth)
                        .map(|w| (bar, w)),
                );
            };
            match (status(x, a), status(y, b)) {
                (Some(t), None) => force(y, b, !t),
                (None, Some(t)) => force(x, a, !t),
                _ => {}
            }
        }
        Note::ToldNot { w, x } => return only_bars(w, &|p| p != x),
        Note::ToldTrait { x, what, yes } => gone.extend(
            bits(st.open[x])
                .filter(|&w| what.fits(&core.words[w].text) != yes)
                .map(|w| (x, w)),
        ),
        _ => unreachable!("plain() has replaced the rest"),
    }
    gone
}

/// Subsets of `items` with two or three members.
fn small_groups(items: &[usize]) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            out.push(vec![items[i], items[j]]);
        }
    }
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            for k in j + 1..items.len() {
                out.push(vec![items[i], items[j], items[k]]);
            }
        }
    }
    out
}

fn placement(st: &State, reason: Reason, bar: usize, word: usize) -> Step {
    let mut gone: Vec<(usize, usize)> = bits(st.open[bar])
        .filter(|&w| w != word)
        .map(|w| (bar, w))
        .collect();
    let others = st.bars_for(word).into_iter().filter(|&b| b != bar);
    gone.extend(others.map(|b| (b, word)));
    Step {
        reason,
        place: Some((bar, word)),
        gone,
    }
}

/// The easiest deduction available, or `None` when a guess would be needed.
pub fn next_step(core: &Core, st: &State) -> Option<Step> {
    let free = |b: &usize| !st.placed[*b];
    let bars: Vec<usize> = (0..core.bars.len()).filter(free).collect();
    for &b in &bars {
        if st.open[b].count_ones() == 1 {
            let word = st.open[b].trailing_zeros() as usize;
            return Some(placement(st, Reason::Only, b, word));
        }
    }
    let must = used(core);
    for w in bits(must) {
        if let [b] = st.bars_for(w)[..] {
            if !st.placed[b] {
                return Some(placement(st, Reason::Home, b, w));
            }
        }
    }
    let mut order: Vec<usize> = (0..core.notes.len()).collect();
    order.sort_by_key(|&i| note_cost(&core.notes[i]));
    for i in order {
        let gone = note_removes(core, st, &core.notes[i]);
        if !gone.is_empty() {
            return Some(Step {
                reason: Reason::Note(i),
                place: None,
                gone,
            });
        }
    }
    for class in 0..3 {
        let here: Vec<usize> = (bars.iter().copied())
            .filter(|&b| core.bars[b].class == class)
            .collect();
        for group in small_groups(&here) {
            let union = group.iter().fold(0, |m, &b| m | st.open[b]);
            if union.count_ones() as usize != group.len() {
                continue;
            }
            let rest = here.iter().filter(|b| !group.contains(b));
            let gone: Vec<_> = rest
                .flat_map(|&b| bits(st.open[b] & union).map(move |w| (b, w)))
                .collect();
            if !gone.is_empty() {
                return Some(Step {
                    reason: Reason::GroupBars(group, union),
                    place: None,
                    gone,
                });
            }
        }
        let homeless: Vec<usize> = bits(must)
            .filter(|&w| core.words[w].class == class)
            .filter(|&w| !(0..core.bars.len()).any(|b| st.placed[b] && st.open[b] == 1 << w))
            .collect();
        for group in small_groups(&homeless) {
            let mask = group.iter().fold(0, |m, &w| m | 1 << w);
            let homes: Vec<usize> = (here.iter().copied())
                .filter(|&b| st.open[b] & mask != 0)
                .collect();
            if homes.len() != group.len() {
                continue;
            }
            let gone: Vec<_> = (homes.iter())
                .flat_map(|&b| bits(st.open[b] & !mask).map(move |w| (b, w)))
                .collect();
            if !gone.is_empty() {
                return Some(Step {
                    reason: Reason::GroupWords(homes, mask),
                    place: None,
                    gone,
                });
            }
        }
    }
    None
}

fn note_cost(note: &Note) -> u32 {
    match note.kind() {
        0 | 1 | 6 => 2,
        2 | 3 | 10 => 3,
        4 | 5 | 7 | 8 | 9 | 13 | 18 => 4,
        15..=17 => 6,
        _ => 5,
    }
}

/// How much thought a step takes, roughly.
pub fn cost(core: &Core, step: &Step) -> u32 {
    match &step.reason {
        Reason::Only => 1,
        Reason::Home => 2,
        Reason::Note(i) => note_cost(&core.notes[*i]),
        Reason::GroupBars(..) | Reason::GroupWords(..) => 6,
    }
}

/// Runs the steps to the end. The state says whether it got there.
pub fn solve(core: &Core) -> (State, Vec<Step>) {
    let mut st = State::new(core);
    let mut steps = Vec::new();
    while let Some(step) = next_step(core, &st) {
        st.apply(&step);
        steps.push(step);
    }
    (st, steps)
}

/// Is there a reading note that the sheet has more than one solution without?
pub fn must_read(core: &Core) -> bool {
    (0..core.notes.len()).any(|i| {
        let mut less = core.clone();
        let note = less.notes.remove(i);
        !note.told().is_empty() && count_solutions(&less, 2) > 1
    })
}

/// Counts solutions by trying everything, stopping at `limit`.
pub fn count_solutions(core: &Core, limit: usize) -> usize {
    fn go(core: &Core, under: &mut Vec<usize>, limit: usize, found: &mut usize) {
        if *found >= limit {
            return;
        }
        let bar = under.len();
        if bar == core.bars.len() {
            if core.notes.iter().all(|n| core.holds(n, under)) {
                *found += 1;
            }
            return;
        }
        for w in 0..core.words.len() {
            if core.fits(bar, w) && !under.contains(&w) {
                under.push(w);
                go(core, under, limit, found);
                under.pop();
            }
        }
    }
    let mut found = 0;
    go(core, &mut Vec::new(), limit, &mut found);
    found
}

fn join(items: &[String], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., end] => format!("{} {last} {end}", init.join(", ")),
    }
}

pub fn list_words(
    core: &Core,
    text: &Text,
    words: impl Iterator<Item = usize>,
    joiner: &str,
) -> String {
    let names: Vec<String> = words
        .map(|w| format!("{} {}", text.notes["the"], core.words[w].text))
        .collect();
    join(&names, &text.notes[joiner])
}

fn list_bars(text: &Text, bars: &[usize]) -> String {
    if bars.is_empty() {
        return text.notes["none"].clone();
    }
    let names: Vec<String> = bars.iter().map(|b| (b + 1).to_string()).collect();
    names.join(", ")
}

/// Says why a step works, looking at the state before it. For a reading note it first
/// says which bars the document is talking about.
pub fn explain(core: &Core, text: &Text, st: &State, step: &Step) -> String {
    let mut out = String::new();
    if let Reason::Note(i) = step.reason {
        for x in core.notes[i].told() {
            let number = (x + 1).to_string();
            let told = core.bars[x].told.as_deref().unwrap_or_default();
            out += &fill(&text.notes["where_told"], &[("b1", &number), ("d1", told)]);
            out.push(' ');
        }
    }
    out + &reasoning(core, text, st, step)
}

fn reasoning(core: &Core, text: &Text, st: &State, step: &Step) -> String {
    let say = |key: &str, values: &[(&str, String)]| {
        let refs: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        fill(&text.notes[key], &refs)
    };
    let word = |w: usize| core.words[w].text.clone();
    let bar = |b: usize| (b + 1).to_string();
    let sec = |s: usize| ["A", "B", "C"][s].to_string();
    let open_set = |b: usize, f: &dyn Fn(&str) -> String| {
        let mut all: Vec<String> = bits(st.open[b]).map(|w| f(&core.words[w].text)).collect();
        all.sort_by_key(|s| (s.len(), s.clone()));
        all.dedup();
        all.join(", ")
    };
    match &step.reason {
        Reason::Only | Reason::Home => {
            let Some((b, w)) = step.place else {
                return String::new();
            };
            let key = if step.reason == Reason::Only {
                "only"
            } else if core.spare(core.words[w].class) == 0 {
                "home"
            } else {
                "home_named"
            };
            say(key, &[("b1", bar(b)), ("w1", word(w))])
        }
        Reason::GroupBars(bars, mask) => say(
            "group_bars",
            &[
                ("p1", list_bars(text, bars)),
                ("p2", list_words(core, text, bits(*mask), "and")),
            ],
        ),
        Reason::GroupWords(bars, mask) => say(
            "group_words",
            &[
                ("p1", list_bars(text, bars)),
                ("p2", list_words(core, text, bits(*mask), "and")),
            ],
        ),
        Reason::Note(i) => match core.notes[*i].plain() {
            Note::Section { w, s } => say("why_section", &[("w1", word(w)), ("s1", sec(s))]),
            Note::NotSection { w, s } => say("why_notsection", &[("w1", word(w)), ("s1", sec(s))]),
            Note::EitherBar { w, .. } => say("why_eitherbar", &[("w1", word(w))]),
            Note::Together { a, b }
            | Note::Apart { a, b }
            | Note::Before { a, b }
            | Note::Neighbours { a, b } => say(
                "why_words",
                &[
                    ("w1", word(a)),
                    ("w2", word(b)),
                    ("p1", list_bars(text, &st.bars_for(a))),
                    ("p2", list_bars(text, &st.bars_for(b))),
                ],
            ),
            Note::Alpha { x, y } => {
                let texts = |b: usize| bits(st.open[b]).map(word);
                say(
                    "why_alpha",
                    &[
                        ("b1", bar(x)),
                        ("b2", bar(y)),
                        ("e1", texts(x).min().unwrap_or_default()),
                        ("e2", texts(y).max().unwrap_or_default()),
                    ],
                )
            }
            Note::Longer { x, y } | Note::SameLength { x, y } => {
                let len = |w: &str| w.len().to_string();
                say(
                    "why_length",
                    &[
                        ("b1", bar(x)),
                        ("b2", bar(y)),
                        ("e1", open_set(x, &len)),
                        ("e2", open_set(y, &len)),
                    ],
                )
            }
            Note::SameInitial { x, y } => {
                let first = |w: &str| w[..1].to_string();
                say(
                    "why_initial",
                    &[
                        ("b1", bar(x)),
                        ("b2", bar(y)),
                        ("e1", open_set(x, &first)),
                        ("e2", open_set(y, &first)),
                    ],
                )
            }
            Note::Count { s, what, .. } => {
                let (mut sure, mut unsure) = (Vec::new(), Vec::new());
                for x in (0..core.bars.len()).filter(|&x| core.bars[x].section == s) {
                    let yes = bits(st.open[x]).filter(|&w| what.fits(&core.words[w].text));
                    match yes.count() {
                        0 => {}
                        n if n == st.open[x].count_ones() as usize => sure.push(x),
                        _ => unsure.push(x),
                    }
                }
                let bars = |list: &[usize]| {
                    if list.is_empty() {
                        text.notes["none"].clone()
                    } else {
                        say("bars_named", &[("p1", list_bars(text, list))])
                    }
                };
                say("why_count", &[("e1", bars(&sure)), ("e2", bars(&unsure))])
            }
            Note::OneOfTwo { .. } => say("why_oneoftwo", &[]),
            Note::ToldNot { w, x } => say("why_not", &[("b1", bar(x)), ("w1", word(w))]),
            Note::ToldTrait { x, .. } => say("why_trait", &[("b1", bar(x))]),
            _ => unreachable!("plain() has replaced the rest"),
        },
    }
}
