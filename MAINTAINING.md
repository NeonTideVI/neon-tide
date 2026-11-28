# Maintaining Neon Tide

For maintainers and reviewers: how to review, merge and release. Everything here is done on
GitHub; nothing depends on one person's computer.

## Reviewing a pull request

1. **Is it agreed?** Larger changes need an issue where the approach was agreed. If not, ask for one.
2. **One topic?** Ask for unrelated changes to be split off.
3. **Checks green?** The `Checks` run must pass: formatting, lints, tests, build and the file check.
   For a first-time contributor, approve the workflow run first (GitHub asks).
4. **No saves or personal data.** No save files, decrypted saves, plates, account IDs, save titles or
   screenshots with names in them. The file check catches many but not all.
5. **How sure is it?** New save values need evidence: a save, or a source that allows its use. The
   code comment should say how sure it is ("seen in 3 saves", "a guess", "tried in the game").
6. **Saving and vehicles:** ask for the `--selftest` output on at least one save, before and after.
7. **Data from elsewhere** must be credited in `CREDITS.md` in the same pull request, and must come
   from a source that allows it.

Approve with a short note on what you checked. Merge with **Squash and merge**.

## Triage

- Label new issues (`bug`, `finding`, `idea`, `needs-triage`, `needs-evidence`, `confirmed`, `trial`,
  `good first issue`, `help wanted`), close duplicates, and move questions to Discussions.
- Saves offered in a "finding" issue: ask for them privately. Put only the result (hashes, part lists,
  what it shows) in the code. Never upload a save, and delete it when you are done.

## Making a release

1. **Pull request:** raise `version` in `neon-save-editor/Cargo.toml` and add a `## New in <version>`
   section at the top of `CHANGELOG.md`, written for players. Merge it like any change.
2. **Tag** the merged commit on `main`:
   ```
   git checkout main
   git pull
   git tag v<version>
   git push origin v<version>
   ```
   The tag must match the version exactly (`v0.5.16` for `0.5.16`).
3. **Wait** for the `Release` workflow (Actions tab, about 15 minutes). It checks the tag, runs the
   tests, builds the program and creates a **draft** release with the zip, `latest.txt` and the
   SHA-256.
4. **Check the draft:** download the zip, run the program, open a save and run `--selftest` on it.
   Ideally a second maintainer does the same.
5. **Publish** the draft ("Publish release", not as a pre-release). From that moment the in-app
   updater offers it to everyone.

If something is wrong, delete the draft and the tag (`git push origin :refs/tags/v<version>`), fix
it in a pull request and tag again. A published release is never changed: release a new version.

To see what a release will contain without making one, run `packaging/package.ps1` locally after
a build (see its first lines). It writes the same files into `dist/`.

## Repository settings (owners)

Set once, and check them when something changes:

| Where | Setting |
|---|---|
| General | Issues and Discussions on; Wiki and Projects off. Pull requests: **squash merging** only; *Always suggest updating pull request branches*; *Automatically delete head branches*. |
| Rules > Rulesets: `main` | Restrict deletions, block force pushes, require linear history, require a pull request (1 approval, dismiss stale approvals, **require review from Code Owners**, require conversation resolution), require the status check `Checks`. Bypass: the `maintainers` team, *for pull requests only* (for the small-team exception in GOVERNANCE.md). |
| Rules > Rulesets: tags `v*` | Only the `maintainers` team can create, update or delete version tags. |
| Actions > General | Fork pull request workflows: require approval for first-time contributors. Workflow permissions: read repository contents only. |
| Code security | Private vulnerability reporting, Dependabot alerts and security updates, secret scanning with push protection. |
| Organization | Require two-factor authentication for all members. At least two owners. |

## The website

The download page and step-by-step guide at <https://neontidevi.netlify.app> are kept outside this
repository. The program's update check does not use it: it reads the GitHub releases.
