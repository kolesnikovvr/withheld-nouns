//! The puzzle itself: bars, cards and notes, and what each note means.

use crate::text::{fill, has_double, Text};

#[derive(Clone, Debug)]
pub struct Word {
    /// 0 who, 1 what, 2 where
    pub class: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub class: usize,
    pub section: usize,
    /// Letters the tape can cover: at least the length of the word.
    pub width: usize,
    /// Where letters with tails (g j p q y) poke out below, a bit per letter.
    pub tails: u32,
    /// What the document says about the hidden thing, true of no other bar.
    pub told: Option<String>,
    pub answer: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    Double,
    Letter(char),
}

impl Trait {
    pub fn fits(self, word: &str) -> bool {
        match self {
            Trait::Double => has_double(word),
            Trait::Letter(c) => word.contains(c),
        }
    }
}

/// Numbers are indexes: `w`/`a`/`b` are words, `x`/`y` are bars, `s` is a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    Section {
        w: usize,
        s: usize,
    },
    NotSection {
        w: usize,
        s: usize,
    },
    Together {
        a: usize,
        b: usize,
    },
    Apart {
        a: usize,
        b: usize,
    },
    Before {
        a: usize,
        b: usize,
    },
    Neighbours {
        a: usize,
        b: usize,
    },
    EitherBar {
        w: usize,
        x: usize,
        y: usize,
    },
    Alpha {
        x: usize,
        y: usize,
    },
    Longer {
        x: usize,
        y: usize,
    },
    SameLength {
        x: usize,
        y: usize,
    },
    SameInitial {
        x: usize,
        y: usize,
    },
    Count {
        s: usize,
        what: Trait,
        n: usize,
    },
    OneOfTwo {
        x: usize,
        a: usize,
        y: usize,
        b: usize,
    },
    // Reading notes name a bar by what the document says about it, not by its number.
    ToldNot {
        w: usize,
        x: usize,
    },
    ToldEither {
        w: usize,
        x: usize,
        y: usize,
    },
    ToldAlpha {
        x: usize,
        y: usize,
    },
    ToldLonger {
        x: usize,
        y: usize,
    },
    ToldSameLength {
        x: usize,
        y: usize,
    },
    ToldTrait {
        x: usize,
        what: Trait,
        yes: bool,
    },
}

pub const KINDS: usize = 19;

impl Note {
    pub fn kind(&self) -> usize {
        match self {
            Note::Section { .. } => 0,
            Note::NotSection { .. } => 1,
            Note::Together { .. } => 2,
            Note::Apart { .. } => 3,
            Note::Before { .. } => 4,
            Note::Neighbours { .. } => 5,
            Note::EitherBar { .. } => 6,
            Note::Alpha { .. } => 7,
            Note::Longer { .. } => 8,
            Note::SameLength { .. } => 9,
            Note::SameInitial { .. } => 10,
            Note::Count { .. } => 11,
            Note::OneOfTwo { .. } => 12,
            Note::ToldNot { .. } => 13,
            Note::ToldEither { .. } => 14,
            Note::ToldAlpha { .. } => 15,
            Note::ToldLonger { .. } => 16,
            Note::ToldSameLength { .. } => 17,
            Note::ToldTrait { .. } => 18,
        }
    }

    /// Bars that the player has to find by reading. Empty for ordinary notes.
    pub fn told(&self) -> Vec<usize> {
        match *self {
            Note::ToldNot { x, .. } | Note::ToldTrait { x, .. } => vec![x],
            Note::ToldEither { x, y, .. }
            | Note::ToldAlpha { x, y }
            | Note::ToldLonger { x, y }
            | Note::ToldSameLength { x, y } => vec![x, y],
            _ => Vec::new(),
        }
    }

    /// The same note with bar numbers in place of descriptions, where there is one.
    pub fn plain(&self) -> Note {
        match *self {
            Note::ToldEither { w, x, y } => Note::EitherBar { w, x, y },
            Note::ToldAlpha { x, y } => Note::Alpha { x, y },
            Note::ToldLonger { x, y } => Note::Longer { x, y },
            Note::ToldSameLength { x, y } => Note::SameLength { x, y },
            other => other,
        }
    }

    /// Bars the note shows by number.
    pub fn numbers(&self) -> Vec<usize> {
        match *self {
            Note::EitherBar { x, y, .. }
            | Note::Alpha { x, y }
            | Note::Longer { x, y }
            | Note::SameLength { x, y }
            | Note::SameInitial { x, y }
            | Note::OneOfTwo { x, y, .. } => vec![x, y],
            _ => Vec::new(),
        }
    }

    /// Words the note says are somewhere in the document.
    pub fn names(&self) -> Vec<usize> {
        match *self {
            Note::Section { w, .. }
            | Note::NotSection { w, .. }
            | Note::EitherBar { w, .. }
            | Note::ToldEither { w, .. } => vec![w],
            Note::Together { a, b }
            | Note::Apart { a, b }
            | Note::Before { a, b }
            | Note::Neighbours { a, b } => vec![a, b],
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Core {
    pub bars: Vec<Bar>,
    pub words: Vec<Word>,
    pub notes: Vec<Note>,
}

impl Core {
    /// Could the word physically be under the bar? Class, length and tails only.
    pub fn fits(&self, bar: usize, word: usize) -> bool {
        let (b, w) = (&self.bars[bar], &self.words[word]);
        b.class == w.class && w.text.len() <= b.width && crate::text::tails(&w.text) == b.tails
    }

    pub fn spare(&self, class: usize) -> usize {
        let cards = self.words.iter().filter(|w| w.class == class).count();
        cards - self.bars.iter().filter(|b| b.class == class).count()
    }

    pub fn answers(&self) -> Vec<usize> {
        self.bars.iter().map(|b| b.answer).collect()
    }

    /// Is the note true when `under[bar]` is the word under each bar? This is the plain
    /// meaning of a note. The solver does not use it, so it can check the solver.
    pub fn holds(&self, note: &Note, under: &[usize]) -> bool {
        let at = |w: usize| under.iter().position(|&u| u == w);
        let text = |x: usize| self.words[under[x]].text.as_str();
        let section = |x: usize| self.bars[x].section;
        let both = |a, b, ok: &dyn Fn(usize, usize) -> bool| match (at(a), at(b)) {
            (Some(p), Some(q)) => ok(p, q),
            _ => false,
        };
        match note.plain() {
            Note::Section { w, s } => at(w).is_some_and(|x| section(x) == s),
            Note::NotSection { w, s } => at(w).is_some_and(|x| section(x) != s),
            Note::Together { a, b } => both(a, b, &|p, q| section(p) == section(q)),
            Note::Apart { a, b } => both(a, b, &|p, q| section(p) != section(q)),
            Note::Before { a, b } => both(a, b, &|p, q| p < q),
            Note::Neighbours { a, b } => both(a, b, &|p, q| p.abs_diff(q) == 1),
            Note::EitherBar { w, x, y } => under[x] == w || under[y] == w,
            Note::Alpha { x, y } => text(x) < text(y),
            Note::Longer { x, y } => text(x).len() > text(y).len(),
            Note::SameLength { x, y } => text(x).len() == text(y).len(),
            Note::SameInitial { x, y } => text(x).as_bytes()[0] == text(y).as_bytes()[0],
            Note::Count { s, what, n } => {
                let hits = (0..under.len())
                    .filter(|&x| section(x) == s && what.fits(text(x)))
                    .count();
                hits == n
            }
            Note::OneOfTwo { x, a, y, b } => (under[x] == a) != (under[y] == b),
            Note::ToldNot { w, x } => under[x] != w,
            Note::ToldTrait { x, what, yes } => what.fits(text(x)) == yes,
            _ => unreachable!("plain() has replaced the rest"),
        }
    }

    pub fn say(&self, text: &Text, note: &Note) -> String {
        let word = |w: usize| self.words[w].text.clone();
        let bar = |x: usize| (x + 1).to_string();
        let sec = |s: usize| ["A", "B", "C"][s].to_string();
        let t = |key: &str, values: &[(&str, String)]| {
            let refs: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
            fill(&text.notes[key], &refs)
        };
        let words = |key: &str, a, b| t(key, &[("w1", word(a)), ("w2", word(b))]);
        let bars = |key: &str, x, y| t(key, &[("b1", bar(x)), ("b2", bar(y))]);
        let told = |x: usize| self.bars[x].told.clone().unwrap_or_default();
        let pair = |key: &str, x, y| t(key, &[("d1", told(x)), ("d2", told(y))]);
        match *note {
            Note::Section { w, s } => t("section", &[("w1", word(w)), ("s1", sec(s))]),
            Note::NotSection { w, s } => t("notsection", &[("w1", word(w)), ("s1", sec(s))]),
            Note::Together { a, b } => words("together", a, b),
            Note::Apart { a, b } => words("apart", a, b),
            Note::Before { a, b } => words("before", a, b),
            Note::Neighbours { a, b } => words("neighbours", a, b),
            Note::EitherBar { w, x, y } => t(
                "eitherbar",
                &[("w1", word(w)), ("b1", bar(x)), ("b2", bar(y))],
            ),
            Note::Alpha { x, y } => bars("alpha", x, y),
            Note::Longer { x, y } => bars("longer", x, y),
            Note::SameLength { x, y } => bars("samelength", x, y),
            Note::SameInitial { x, y } => bars("sameinitial", x, y),
            Note::Count { s, what, n } => {
                let total = self.bars.iter().filter(|b| b.section == s).count();
                let amount = match n {
                    0 => "count_none".to_string(),
                    n if n == total => "count_all".to_string(),
                    n => format!("count_{n}"),
                };
                // "None of the 3 bars hides", "Exactly one hides", "Exactly two hide".
                let hide = if n <= 1 { "hide_one" } else { "hide_many" };
                let mut values = vec![
                    ("s1", sec(s)),
                    ("n", text.notes[&amount].clone()),
                    ("t", total.to_string()),
                    ("hide", text.notes[hide].clone()),
                ];
                match what {
                    Trait::Double => t("count_double", &values),
                    Trait::Letter(c) => {
                        values.push(("l", c.to_string()));
                        t("count_letter", &values)
                    }
                }
            }
            Note::OneOfTwo { x, a, y, b } => t(
                "oneoftwo",
                &[
                    ("b1", bar(x)),
                    ("w1", word(a)),
                    ("b2", bar(y)),
                    ("w2", word(b)),
                ],
            ),
            Note::ToldNot { w, x } => t("told_not", &[("w1", word(w)), ("d1", told(x))]),
            Note::ToldEither { w, x, y } => t(
                "told_either",
                &[("w1", word(w)), ("d1", told(x)), ("d2", told(y))],
            ),
            Note::ToldAlpha { x, y } => pair("told_alpha", x, y),
            Note::ToldLonger { x, y } => pair("told_longer", x, y),
            Note::ToldSameLength { x, y } => pair("told_samelength", x, y),
            Note::ToldTrait { x, what, yes } => match what {
                Trait::Double => {
                    let key = if yes { "told_double" } else { "told_nodouble" };
                    t(key, &[("d1", told(x))])
                }
                Trait::Letter(c) => {
                    let key = if yes { "told_letter" } else { "told_noletter" };
                    t(key, &[("d1", told(x)), ("l", c.to_string())])
                }
            },
        }
    }
}
