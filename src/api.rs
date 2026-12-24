//! One text request in, one JSON answer out. The page and the command line share it.
//!
//! `daily <day>`, `practice <seed> <level>`, `tutorial`,
//! `hint|<puzzle request>|<bar:word,..inked>|<bar:word,..crossed off>`,
//! `why|<puzzle request>|<bar:word,..inked>|<bar>:<word>`

use crate::generate::{daily, practice, tutorial, Piece, Puzzle};
use crate::puzzle::Note;
use crate::solve::{explain, list_words, next_step, note_removes, Reason, State};
use crate::text::{english, fill, Text};

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn array(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

fn pieces(list: &[Piece]) -> String {
    array(list.iter().map(|p| match p {
        Piece::Text(t) => quote(t),
        Piece::Bar(b) => b.to_string(),
    }))
}

/// A note with the bars, words and section it names openly. For a reading note the page
/// learns only that it is one: which bars it means is for the player to find.
fn note_json(text: &Text, p: &Puzzle, note: &Note) -> String {
    let list = |items: Vec<usize>| array(items.iter().map(usize::to_string));
    let mut words = note.names();
    if let Note::OneOfTwo { a, b, .. } = *note {
        words.extend([a, b]);
    }
    let section = match *note {
        Note::Section { s, .. } | Note::NotSection { s, .. } | Note::Count { s, .. } => {
            s.to_string()
        }
        _ => "null".to_string(),
    };
    format!(
        "{{\"text\":{},\"read\":{},\"bars\":{},\"words\":{},\"section\":{section}}}",
        quote(&p.core.say(text, note)),
        !note.told().is_empty(),
        list(note.numbers()),
        list(words),
    )
}

pub fn puzzle_json(text: &Text, p: &Puzzle) -> String {
    let core = &p.core;
    let start = State::new(core);
    let bars =
        core.bars.iter().enumerate().map(|(i, b)| {
            format!(
            "{{\"class\":{},\"section\":{},\"width\":{},\"tails\":{},\"answer\":{},\"open\":{}}}",
            b.class,
            b.section,
            b.width,
            array((0..b.width).filter(|i| b.tails >> i & 1 == 1).map(|i| i.to_string())),
            b.answer,
            array(
                (0..core.words.len())
                    .filter(|w| start.open[i] >> w & 1 == 1)
                    .map(|w| w.to_string())
            )
        )
        });
    let words = core
        .words
        .iter()
        .map(|w| format!("{{\"class\":{},\"text\":{}}}", w.class, quote(&w.text)));
    format!(
        "{{\"level\":{},\"cost\":{},\"title\":{},\"office\":{},\"heads\":{},\"sections\":{},\"closing\":{},\"bars\":{},\"words\":{},\"spare\":{},\"notes\":{}}}",
        p.level,
        p.cost,
        quote(&p.sheet.title),
        quote(&p.sheet.office),
        array(p.sheet.heads.iter().map(|h| quote(h))),
        array(p.sheet.sections.iter().map(|s| pieces(s))),
        pieces(&p.sheet.closing),
        array(bars),
        array(words),
        array((0..3).map(|c| core.spare(c).to_string())),
        array(core.notes.iter().map(|n| note_json(text, p, n))),
    )
}

fn pairs(list: &str) -> Vec<(usize, usize)> {
    list.split(',')
        .filter_map(|p| p.split_once(':'))
        .filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .collect()
}

fn find(text: &Text, request: &str) -> Option<Puzzle> {
    let mut words = request.split(' ');
    match words.next()? {
        "daily" => Some(daily(text, words.next()?.parse().ok()?)),
        "practice" => {
            let seed = words.next()?.parse().ok()?;
            Some(practice(text, seed, words.next()?.parse().ok()?))
        }
        "tutorial" => Some(tutorial(text)),
        _ => None,
    }
}

fn state(p: &Puzzle, inked: &str) -> State {
    let mut st = State::new(&p.core);
    for (b, w) in pairs(inked) {
        if p.core.bars.get(b).is_some_and(|bar| bar.answer == w) {
            st.place(b, w);
        }
    }
    st
}

fn hint(text: &Text, p: &Puzzle, inked: &str, crossed: &str) -> String {
    let core = &p.core;
    let mut st = state(p, inked);
    let crossed = pairs(crossed);
    for &(b, w) in &crossed {
        if core.bars.get(b).is_some_and(|bar| bar.answer == w) && !st.placed[b] {
            return format!("{{\"type\":\"cross\",\"bar\":{b},\"word\":{w}}}");
        }
    }
    while let Some(step) = next_step(core, &st) {
        let news: Vec<_> = step.gone.iter().filter(|g| !crossed.contains(g)).collect();
        if step.place.is_none() && news.is_empty() {
            st.apply(&step);
            continue;
        }
        let mut bars: Vec<usize> = match (&step.reason, step.place) {
            (_, Some((b, _))) => vec![b],
            (Reason::GroupBars(bars, _) | Reason::GroupWords(bars, _), _) => bars.clone(),
            _ => news.iter().map(|g| g.0).collect(),
        };
        bars.sort_unstable();
        bars.dedup();
        let note = match step.reason {
            Reason::Note(i) => i.to_string(),
            _ => "null".to_string(),
        };
        let place = step
            .place
            .map_or("null".into(), |(b, w)| format!("[{b},{w}]"));
        let mut result = Vec::new();
        if step.place.is_none() {
            for b in 0..core.bars.len() {
                let mut lost = news.iter().filter(|g| g.0 == b).map(|g| g.1).peekable();
                if lost.peek().is_some() {
                    let words = list_words(core, text, lost, "or");
                    let number = (b + 1).to_string();
                    result.push(fill(
                        &text.notes["gone"],
                        &[("b1", &number), ("p1", &words)],
                    ));
                }
            }
        }
        return format!(
            "{{\"type\":\"step\",\"note\":{note},\"bars\":{},\"why\":{},\"result\":{},\"place\":{place},\"gone\":{}}}",
            array(bars.iter().map(|b| b.to_string())),
            quote(&explain(core, text, &st, &step)),
            quote(&result.join(" ")),
            array(news.iter().map(|(b, w)| format!("[{b},{w}]"))),
        );
    }
    "{\"type\":\"done\"}".to_string()
}

/// The single note that already rules out a word, if there is one.
fn why(p: &Puzzle, inked: &str, wrong: &str) -> String {
    let st = state(p, inked);
    let Some(&target) = pairs(wrong).first() else {
        return "{\"note\":null}".to_string();
    };
    let notes = &p.core.notes;
    let found = (0..notes.len()).find(|&i| note_removes(&p.core, &st, &notes[i]).contains(&target));
    format!(
        "{{\"note\":{}}}",
        found.map_or("null".into(), |i| i.to_string())
    )
}

pub fn handle(request: &str) -> String {
    let text = english();
    let parts: Vec<&str> = request.split('|').collect();
    let answer = match parts[..] {
        [one] => find(text, one).map(|p| puzzle_json(text, &p)),
        ["hint", id, inked, crossed] => find(text, id).map(|p| hint(text, &p, inked, crossed)),
        ["why", id, inked, wrong] => find(text, id).map(|p| why(&p, inked, wrong)),
        _ => None,
    };
    answer.unwrap_or_else(|| "{\"error\":\"unknown request\"}".to_string())
}
