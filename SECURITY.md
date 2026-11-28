# Security

Neon Tide rewrites save files and can update itself from the project's GitHub releases. A flaw in either could harm
players, so report it privately.

## How to report

Use GitHub's private reporting: **Security > Report a vulnerability** on this repository. Do not open
a public issue, and do not include anyone's save. Say what you found, how to reproduce it, and what it
could do.

You will get an answer within a week. Fixes are released before the problem is made public.

## In scope

- The updater (`src/update.rs`) and the release workflow (`.github/workflows/release.yml`, `packaging/`):
  anything that could make it install a file that is not the published release.
- Writing saves (`src/save.rs`, `src/codec.rs`): anything that could corrupt a save without the tool noticing.
- Anything that sends or stores more than the tool says it does.

## Not in scope

- What the game does with an edited save (report those as bugs).
- Copies of Neon Tide downloaded from anywhere but this repository's releases or the official website.
