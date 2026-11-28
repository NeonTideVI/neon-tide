# Contributing to Neon Tide

Thanks for helping. This project changes people's save files, so it is careful about what goes in.
These rules keep it working and keep it from turning into a mess.

## The short version

1. **Talk first, code second.** For anything larger than a small fix, open an issue (or comment on
   one) and wait until a maintainer agrees on the approach. Unagreed large pull requests may be closed.
2. **One topic per pull request**, as small as it can be. Two fixes are two pull requests.
3. **The checks must pass**: formatting, lints, tests and the file check run automatically.
4. **Never commit or attach saves.** See "Saves and privacy" below.
5. **Say how sure you are.** Mark guesses as guesses in code comments.

## Ways to help

- **Saves from specific situations.** Often the most useful thing. Open a "finding" issue that describes the save; a maintainer will ask for the
  file privately.
- **Testing** a build in the game and reporting exactly what happened.
- **Research**: working out what a hash or a value means. Write it down with the evidence.
- **Code**: fixes and features that were agreed in an issue.

## Saves and privacy

A PS5 save contains the player's PlayStation account ID, and a NinjaSaves or console export
contains more (`param.sfo`, `keystone`). So:

- Never put a save, a decrypted `.jsav`, a backup or a console file in an issue, a pull request,
  a discussion or a commit. The repository refuses such files, but please do not rely on that.
- Share saves only privately with a maintainer, and only your own.
- Findings taken from a save go into the code as hashes and part lists, never as
  whole saves or as anything that identifies a player (no plates, account IDs or save titles).

## Data from elsewhere

- Only use data whose source allows it, and credit it in [`CREDITS.md`](CREDITS.md) in the same pull request.
- Do not use sources that forbid copying, scraping or AI use in their own terms or robots.txt, and do
  not copy from closed-source editors.
- Never commit game files or anything extracted wholesale from them.

## Building and testing

See the README for building. Before you open a pull request:

```
cd neon-save-editor
cargo fmt
cargo clippy --release -- -D warnings
cargo test --release
```

For a change to saving or vehicles, also run the self-test on one of your own saves and say the
result in the pull request:

```
target/release/neon-save-editor.exe --selftest path/to/your/SARC0000
```

It checks that the save reads back exactly, and that every kind of edit (money, plates, adding and
removing vehicles, police builds) writes a save that decrypts and reads back as intended. It writes
nothing to your save.

## Code style

- `cargo fmt` decides formatting. The big data tables (`BUILDS`, `MODELS`, `PRESETS`) are kept one entry
  per line on purpose and are excluded from formatting.
- Comments explain *why* and *how sure*: "seen in 3 saves", "a guess", "tried in the game".
- New save values are only written in the layout seen in real saves; anything else is left untouched,
  and the program says why.

## Review and merging

- Every pull request needs an approving review from a code owner (see `.github/CODEOWNERS`).
  Changes to saving, encryption, the updater, the build and the release files need a maintainer.
- Review comments must be resolved before merging. Pull requests are squashed into one commit.
- Releases are built by GitHub from `main` and published by a maintainer. See [MAINTAINING.md](MAINTAINING.md).
- Want to help review or maintain? See [GOVERNANCE.md](GOVERNANCE.md) for how people join the team.

## Licence of contributions

By opening a pull request you agree that your contribution is published under the project's licence,
GPL-3.0-or-later, and that you have the right to contribute it.

## Behaviour

Be kind and stick to the work. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
