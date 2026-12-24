use withheld_nouns::api::handle;
use withheld_nouns::generate::{daily, practice, FIRST_DAY};
use withheld_nouns::puzzle::Core;
use withheld_nouns::solve::{count_solutions, must_read, next_step, solve, State};
use withheld_nouns::text::{english, tails};

/// Generator 1 is frozen. If this fails, a past day has changed: add a version 2 instead.
const YEAR_ONE: u64 = 0x2ed6_4e1e_dc32_fcec;

fn fnv(hash: u64, text: &str) -> u64 {
    text.bytes().fold(hash, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn assert_fair(core: &Core, name: &str) {
    let answers = core.answers();
    // Every single step must keep the true answer open.
    let mut state = State::new(core);
    while let Some(step) = next_step(core, &state) {
        state.apply(&step);
        for (bar, &word) in answers.iter().enumerate() {
            assert!(
                state.open[bar] >> word & 1 == 1,
                "{name}: unsound step {step:?}"
            );
        }
    }
    assert!(state.solved(), "{name}: needs a guess");
    assert_eq!(count_solutions(core, 2), 1, "{name}: not unique");
    assert!(must_read(core), "{name}: can be solved without reading");
    // No note is there without a reason.
    for i in 0..core.notes.len() {
        let mut less = core.clone();
        less.notes.remove(i);
        assert!(!solve(&less).0.solved(), "{name}: note {i} is not needed");
    }
}

#[test]
fn a_year_of_days_is_fair_and_frozen() {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for day in FIRST_DAY..FIRST_DAY + 366 {
        assert_fair(&daily(english(), day).core, &format!("day {day}"));
        hash = fnv(hash, &handle(&format!("daily {day}")));
    }
    assert_eq!(hash, YEAR_ONE, "digest is {hash:#x}");
}

#[test]
fn practice_sheets_are_fair() {
    for seed in 0..100 {
        for level in [0, 3, 6] {
            assert_fair(
                &practice(english(), seed, level).core,
                &format!("practice {seed} {level}"),
            );
        }
    }
}

#[test]
fn hints_alone_finish_a_sheet() {
    for day in FIRST_DAY..FIRST_DAY + 21 {
        let bars = daily(english(), day).core.bars.len();
        let (mut ink, mut off) = (Vec::new(), Vec::new());
        for _ in 0..200 {
            let hint = handle(&format!(
                "hint|daily {day}|{}|{}",
                ink.join(","),
                off.join(",")
            ));
            assert!(
                !hint.contains('{') || !hint[1..].contains('{'),
                "unfilled: {hint}"
            );
            if hint == "{\"type\":\"done\"}" {
                break;
            }
            let field = |key: &str| {
                let rest = &hint[hint.find(key).expect(key) + key.len()..];
                rest.to_string()
            };
            let place = field("\"place\":");
            if place.starts_with('[') {
                let end = place.find(']').expect("closed");
                ink.push(place[1..end].replace(',', ":"));
            } else {
                let gone = field("\"gone\":[[");
                let end = gone.find("]]").expect("closed");
                off.extend(gone[..end].split("],[").map(|p| p.replace(',', ":")));
            }
        }
        assert_eq!(ink.len(), bars, "day {day}");
    }
}

#[test]
fn crossing_off_the_right_word_is_reported_first() {
    let answer = daily(english(), FIRST_DAY).core.bars[0].answer;
    let hint = handle(&format!("hint|daily {FIRST_DAY}||0:{answer}"));
    assert!(hint.contains("\"type\":\"cross\""), "{hint}");
}

#[test]
fn words_are_plain_and_unique() {
    for list in &english().words {
        let mut seen = std::collections::BTreeSet::new();
        for word in list {
            assert!(word.bytes().all(|b| b.is_ascii_lowercase()), "{word}");
            assert!((3..=11).contains(&word.len()), "{word}");
            assert!(
                !word.ends_with('s') || ["compass", "cactus"].contains(&word.as_str()),
                "{word} looks plural"
            );
            assert!(seen.insert(word), "{word} twice");
        }
    }
    assert_eq!(
        (tails("teapot"), tails("kettle"), tails("gypsum")),
        (1 << 3, 0, 0b111)
    );
}

#[test]
fn every_document_is_complete() {
    assert_eq!(english().docs.len(), 30);
    for doc in &english().docs {
        assert_eq!(doc.heads.len(), 3, "{}", doc.titles[0]);
        assert_eq!(doc.closing.len(), 2, "{}", doc.titles[0]);
        for wordings in &doc.sections {
            assert_eq!(wordings.len(), 2, "{}", doc.titles[0]);
            for line in wordings {
                for slot in ["[who]", "[what]", "[where]"] {
                    assert!(line.contains(slot), "{}: {line}", doc.titles[0]);
                }
                assert!(!line.contains(" a [") && !line.contains(" an ["), "{line}");
            }
        }
    }
}

#[test]
fn bad_requests_do_not_panic() {
    for request in [
        "",
        "daily",
        "daily x",
        "practice 1",
        "hint|x||",
        "why|daily 20812||99:99",
        "hint|daily 20812|99:1|77:2",
    ] {
        assert!(handle(request).starts_with('{'), "{request}");
    }
}

/// A reading note is only fair if its description fits one bar of the sheet.
#[test]
fn descriptions_are_complete_and_distinct() {
    for doc in &english().docs {
        assert_eq!(doc.titles.len(), 2, "{:?}", doc.titles);
        for wording in 0..2 {
            let mut seen = std::collections::BTreeSet::new();
            for s in 0..3 {
                let slots: Vec<&str> = doc.sections[s][wording]
                    .split('[')
                    .skip(1)
                    .map(|p| p.split(']').next().unwrap_or(""))
                    .collect();
                let told = &doc.told[s][wording];
                assert_eq!(told.len(), slots.len(), "{:?} {s}", doc.titles);
                for (slot, text) in slots.iter().zip(told).filter(|(_, t)| *t != "-") {
                    let start = match *slot {
                        "who" => "the person who ",
                        "what" => "the thing that ",
                        _ => "the place ",
                    };
                    assert!(text.starts_with(start), "{text}");
                    assert!(seen.insert(text), "twice in one sheet: {text}");
                }
            }
            assert!(seen.len() >= 6, "{:?}", doc.titles);
        }
    }
}
