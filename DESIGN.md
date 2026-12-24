# Withheld Nouns: design

An invented office covers the nouns in its own paperwork, out of caution. The player lifts the tape.

## Rules

1. Every bar hides one noun from the card drawer: a **who**, a **what** or a **where**. No card is used twice. Some days a few cards are left over, and the drawer says how many.
2. The tape is honest. It starts at the first letter and is never shorter than its word (it may be longer). Letters with tails (g j p q y) poke out underneath, each right below its place. No tail showing means no such letter.
3. The auditor's margin notes are always true. A note that says a word is used, or where it is, proves it is not a spare.
4. Pencil is free; ink is checked.

## Reading notes

Some notes do not give a bar number. They name a bar by what the document says about it: "the kettle is not the thing that was sat on", "the word for the person who waved has more letters than the word for the place that the wind went through". The player has to read the sheet to learn which bar is meant.

- Each passage in `documents.txt` is followed by a line of descriptions, one per slot, or `-` where the prose is not clear enough.
- A description restates what the passage says and fits one slot of the whole sheet, counting words printed openly too. So a sheet always uses one wording throughout, in practice as well. A test checks that no description appears twice in a sheet; that each is true and fits only once is a matter of reading, done by hand.
- Negative descriptions ("is not magnetic") are avoided: they could be true of anything.
- A sheet ships only if at least one reading note is necessary: without it, brute force finds a second solution. This holds every day, not only from Tuesday.
- The hint first says which bar the prose means, then makes the deduction. In the page, reading notes are marked as such in the data but do not reveal their bars.

## Why each step is a deduction

The tape narrows every bar before a note is read, and the page crosses those words off itself because checking them is a chore, not a thought. What remains comes from crossing three kinds of evidence: notes about *words* (which section, which order), notes about *bars* (alphabet, length, letters) and *reading* notes. Each gets stronger as the others shrink the options, so notes are worth rereading. Pairs ("these two bars share these two words") link them.

The reward for each step is a sentence that turns out to be ridiculous.

## What is new

Not guess-the-word (Redactle: type guesses, words appear) and not a suspect grid whose clues unlock (Clues by Sam). The evidence is the failed redaction itself, tape length and stray tails, plus the document's own prose. Nearest relatives are the logic grid and the real-world fact that bars leak word length.

## Guarantees

The solver knows only: last card for a bar, last bar for a card, one note against the current options, and pairs or triples. It never supposes. A puzzle ships only if that solver finishes it; a separate brute-force search that shares no deduction code counts the solutions. The hint is the solver's next step in words.

## Mistakes and streaks

Wrong ink comes back as a "return slip": the word is crossed off that bar, and if one note already ruled it out, the slip quotes it. No lives, no lost day. Hints and slips show in the result, nothing more. Asking for a hint again before anything has changed is free.

A sheet counts for its own day if it was opened on that day, however late it is finished; midnight costs nothing. Sheets opened later can be played but do not count. The streak is the run of counted days ending today, or yesterday while today is open.

## The week

The sheet has a colour for each weekday, like carbon-copy sets, and the work grows: 6 bars and one spare card on Monday, 9 bars and four spares on Sunday. Direct notes ("the kettle is in section B") thin out; comparisons, counts and either/or notes take over. Reading notes appear on every day.

## Frozen generator

No. 1 is 25 December 2026. Before that date the page offers the sample and practice.

A date gives a seed; the seed gives the puzzle. Generator version 1 and `text/en/v1` never change after launch: a digest of 366 days is tested. A change means version 2 with a start date. Only integers and ordered lists are used, so native and WebAssembly builds agree.

## Another language

All prose is in `text/<lang>/v1` and `docs/text.<lang>.js`. Nouns appear only as "the X" in English. A language with cases needs word forms in `words.txt` and a case in the slot, e.g. `[what:gen]`; tails and lengths must be recomputed for its alphabet.
