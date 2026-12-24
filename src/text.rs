//! Loads the prose. Everything a player reads in a document comes from `text/`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub struct Doc {
    /// One title per wording.
    pub titles: Vec<String>,
    pub heads: Vec<String>,
    /// Three sections, two wordings each.
    pub sections: [Vec<String>; 3],
    /// For each passage, what it says about each slot in turn; `-` for nothing clear.
    /// Together with the other passages of the same wording, each is true of one slot only.
    pub told: [Vec<Vec<String>>; 3],
    pub closing: Vec<String>,
}

pub struct Tutorial {
    pub fields: BTreeMap<String, String>,
}

pub struct Text {
    /// who, what, where
    pub words: [Vec<String>; 3],
    pub offices: Vec<String>,
    pub docs: Vec<Doc>,
    pub notes: BTreeMap<String, String>,
    pub tutorial: Tutorial,
}

/// A bit for each letter that hangs below the line, the first letter lowest.
pub fn tails(word: &str) -> u32 {
    let hangs = |c: char| "gjpqy".contains(c);
    let places = word.chars().enumerate().filter(|&(_, c)| hangs(c));
    places.fold(0, |mask, (i, _)| mask | 1 << i)
}

pub fn has_double(word: &str) -> bool {
    word.as_bytes().windows(2).any(|w| w[0] == w[1])
}

/// Replaces `{key}` with its value.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in values {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

fn pairs(source: &str, sep: char) -> BTreeMap<String, String> {
    source
        .lines()
        .filter_map(|l| l.split_once(sep))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn docs(source: &str) -> Vec<Doc> {
    let mut out: Vec<Doc> = Vec::new();
    for line in source.lines() {
        let Some((mark, rest)) = line.split_once(' ') else {
            continue;
        };
        if mark == "@" {
            out.push(Doc {
                titles: rest.split(" | ").map(str::to_string).collect(),
                heads: Vec::new(),
                sections: [Vec::new(), Vec::new(), Vec::new()],
                told: [Vec::new(), Vec::new(), Vec::new()],
                closing: Vec::new(),
            });
            continue;
        }
        let Some(doc) = out.last_mut() else { continue };
        match mark {
            "H" => doc.heads = rest.split(" | ").map(str::to_string).collect(),
            "A" => doc.sections[0].push(rest.to_string()),
            "B" => doc.sections[1].push(rest.to_string()),
            "C" => doc.sections[2].push(rest.to_string()),
            "=" => {
                let told = rest.split(" | ").map(str::to_string).collect();
                let section = (0..3).find(|&s| doc.told[s].len() < doc.sections[s].len());
                doc.told[section.unwrap_or(0)].push(told);
            }
            "Z" => doc.closing.push(rest.to_string()),
            _ => {}
        }
    }
    out
}

pub fn english() -> &'static Text {
    static TEXT: OnceLock<Text> = OnceLock::new();
    TEXT.get_or_init(|| {
        let words = pairs(include_str!("../text/en/v1/words.txt"), ':');
        let list = |key: &str| -> Vec<String> {
            words[key].split_whitespace().map(str::to_string).collect()
        };
        Text {
            words: [list("who"), list("what"), list("where")],
            offices: words["office"].split('|').map(str::to_string).collect(),
            docs: docs(include_str!("../text/en/v1/documents.txt")),
            notes: pairs(include_str!("../text/en/v1/notes.txt"), '='),
            tutorial: Tutorial {
                fields: pairs(include_str!("../text/en/v1/tutorial.txt"), ':'),
            },
        }
    })
}
