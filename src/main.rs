//! `wn`: checks and prints puzzles without a browser.

use std::collections::BTreeMap;
use std::time::Instant;

use withheld_nouns::api::handle;
use withheld_nouns::generate::{daily, weekday, Piece, Puzzle, FIRST_DAY};
use withheld_nouns::solve::{count_solutions, must_read, solve, Reason};
use withheld_nouns::text::english;

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Prints a sheet with the answers in capitals.
fn plain(p: &Puzzle, pieces: &[Piece]) -> String {
    let part = |piece: &Piece| match piece {
        Piece::Text(t) => t.clone(),
        Piece::Bar(b) => p.core.words[p.core.bars[*b].answer].text.to_uppercase(),
    };
    pieces.iter().map(part).collect()
}

fn show(day: i64) {
    let p = daily(english(), day);
    println!(
        "--- day {day} {} | {} | {}",
        DAYS[weekday(day)],
        p.sheet.title,
        p.sheet.office
    );
    for (head, body) in p.sheet.heads.iter().zip(&p.sheet.sections) {
        println!("[{head}] {}", plain(&p, body));
    }
    println!("[end] {}", plain(&p, &p.sheet.closing));
    for note in &p.core.notes {
        println!("  * {}", p.core.say(english(), note));
    }
}

fn check(count: i64) {
    let mut bad = 0;
    let mut times = Vec::new();
    let mut by_day: BTreeMap<usize, Vec<[usize; 4]>> = BTreeMap::new();
    let mut kinds: BTreeMap<usize, usize> = BTreeMap::new();
    let mut groups = 0;
    let (mut reading, mut tails, mut bars) = (0, 0, 0);
    for day in FIRST_DAY..FIRST_DAY + count {
        let start = Instant::now();
        let p = daily(english(), day);
        times.push(start.elapsed().as_micros());
        let (state, steps) = solve(&p.core);
        let answers = p.core.answers();
        let right = (0..answers.len()).all(|b| state.open[b] == 1 << answers[b]);
        let solutions = count_solutions(&p.core, 2);
        if !state.solved() || !right || solutions != 1 {
            bad += 1;
            println!(
                "day {day}: solved {} right {right} solutions {solutions}",
                state.solved()
            );
        }
        groups += usize::from(
            steps
                .iter()
                .any(|s| matches!(s.reason, Reason::GroupBars(..) | Reason::GroupWords(..))),
        );
        reading += usize::from(must_read(&p.core));
        bars += p.core.bars.len();
        tails += p.core.bars.iter().filter(|b| b.tails != 0).count();
        for note in &p.core.notes {
            *kinds.entry(note.kind()).or_default() += 1;
        }
        let row = [
            p.cost as usize,
            steps.len(),
            p.core.notes.len(),
            p.core.bars.len(),
        ];
        by_day.entry(weekday(day)).or_default().push(row);
    }
    times.sort_unstable();
    println!("{count} days, {bad} bad, {groups} need a pair or triple");
    println!("reading note necessary on {reading} days; {tails} of {bars} bars show a tail");
    println!(
        "generation ms: median {:.1}, max {:.1}",
        times[times.len() / 2] as f64 / 1000.0,
        times[times.len() - 1] as f64 / 1000.0
    );
    for (day, rows) in by_day {
        let stat = |i: usize| {
            let mut v: Vec<usize> = rows.iter().map(|r| r[i]).collect();
            v.sort_unstable();
            format!("{}/{}/{}", v[0], v[v.len() / 2], v[v.len() - 1])
        };
        println!(
            "{}: effort {} steps {} notes {} bars {} (min/median/max)",
            DAYS[day],
            stat(0),
            stat(1),
            stat(2),
            stat(3)
        );
    }
    println!("notes by kind {kinds:?}");
}

/// How much text comes back within 60 days.
fn repeats() {
    let mut lines: BTreeMap<String, usize> = BTreeMap::new();
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    for day in FIRST_DAY..FIRST_DAY + 60 {
        let p = daily(english(), day);
        for body in p.sheet.sections.iter().chain([&p.sheet.closing]) {
            let frame: Vec<String> = (body.iter())
                .map(|x| {
                    if let Piece::Text(t) = x {
                        t.clone()
                    } else {
                        "_".into()
                    }
                })
                .collect();
            *lines.entry(frame.concat()).or_default() += 1;
        }
        for word in &p.core.words {
            *words.entry(word.text.clone()).or_default() += 1;
        }
    }
    let total: usize = lines.values().sum();
    println!(
        "60 days: {total} passages, {} repeated",
        total - lines.len()
    );
    let total: usize = words.values().sum();
    let most = words.values().max().copied().unwrap_or(0);
    println!(
        "{total} cards, {} different words, one word at most {most} times",
        words.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number =
        |i: usize, default: i64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(default);
    match args.first().map(String::as_str) {
        Some("check") => check(number(1, 366)),
        Some("repeats") => repeats(),
        Some("show") => {
            for day in 0..number(2, 1) {
                show(FIRST_DAY + number(1, 0) + day);
            }
        }
        Some("ask") => println!("{}", handle(&args[1..].join(" "))),
        Some("dump") => {
            for day in 0..number(1, 366) {
                println!("{}", handle(&format!("daily {}", FIRST_DAY + day)));
            }
        }
        _ => println!(
            "wn check [days] | repeats | show <offset> [count] | dump [days] | ask <request>"
        ),
    }
}
