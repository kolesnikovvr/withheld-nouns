# Withheld Nouns

A daily logic puzzle for the browser. An odd little office has taped over the nouns in its own paperwork. You work out what is under each bar by deduction, never by guessing.

- The tape is never shorter than its word, and letters with tails (g j p q y) poke out below it, each under its own place.
- The notes in the margin are always true. Some call a bar by what the sheet says about it ("the person who waved"), so you have to read the page.
- Pencil is free. Ink is checked.

Everyone gets the same sheet on the same date. There is a practice mode, a sample sheet that teaches the rules, and a hint that explains the next deduction in words. After the third finished sheet a line asks whether you came back; it is a plain link to a GitHub issue, sends nothing and can be dismissed for good. **Continue** leads back to sheets left unfinished. Progress stays in your browser (`localStorage`); the page loads its own files and then makes no requests.

[DESIGN.md](DESIGN.md) has the rules, the reasoning behind them and the weekly difficulty.

## How the promise is kept

The generator is written in Rust and runs in the page as WebAssembly. A sheet is used only if a solver that never supposes anything can finish it. Tests then check the first 366 days and 300 practice sheets: each step is sound, each note is needed, at least one note that depends on reading the document is necessary, and a separate brute-force count finds exactly one solution. The first 366 days are also pinned by a digest, so past sheets cannot change unnoticed.

## Build

Needs Rust with the `wasm32-unknown-unknown` target. There are no dependencies.

```sh
rustup target add wasm32-unknown-unknown
sh build.sh                      # writes docs/withheld_nouns.wasm
python -m http.server -d docs    # then open http://localhost:8000
```

The same compiler version and sources should give the same file. This build used rustc 1.100.1.

## Check

```sh
cargo test --release
node --test tests/store.test.mjs       # saved progress, two tabs, midnight, dates
cargo run --release -- check 366       # fairness, speed, difficulty by weekday
cargo run --release -- repeats         # repeated text over 60 days
cargo run --release -- show 0 7        # print a week with answers
cargo run --release -- dump 366 > native.txt && node check-wasm.mjs native.txt
```

`.cargo/config.toml` matters only for the windows-gnu toolchain.

## Known limits

- No person has yet judged whether the puzzles are fun, or timed them. The difficulty numbers count solver steps.
- 30 document types with two wordings each: passages start to come back, with other nouns, after 60 days.
- Whether a description fits only one bar was checked by reading, not by a machine.
- English only. The text is in `text/en/v1` and `docs/text.en.js`.
- The answers are in the page's memory. Anyone who wants to cheat can.

All people, offices and events in the documents are invented.

Made by AI agents (Claude). Licence: AGPL-3.0-only.
