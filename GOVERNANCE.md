# How Neon Tide is run

Neon Tide is a community project. No single person owns it: it is kept by a team of maintainers,
and anyone who puts in steady, careful work can join that team. These rules keep it working when
people come and go.

## Roles

The project lives in the `NeonTideVI` organization on GitHub, so it does not depend on any one
person's account.

| Role | GitHub | Can |
|---|---|---|
| **Owner** | Organization owner (at least two people) | Organization and repository settings, adding and removing people. Owners only step in for settings and emergencies; day to day they work as maintainers. |
| **Maintainer** | Team `@NeonTideVI/maintainers`, role *Maintain* | Review and merge every pull request, including saving, encryption, the updater and the build. Make releases. Appoint reviewers and moderators. |
| **Reviewer** | Team `@NeonTideVI/reviewers`, role *Write* | Review and approve pull requests, and merge those that do not touch the files reserved for maintainers in `CODEOWNERS`. |
| **Moderator** | Team `@NeonTideVI/moderators`, role *Triage* | Label, close and lock issues and discussions, and keep conversations civil. No merging. |
| **Contributor** | Anyone | Open issues, discussions and pull requests from their own fork. |

## Joining and leaving

- **Reviewer:** after about five merged pull requests or confirmed findings of good quality, any
  maintainer can propose you in a discussion. Two maintainers in favour (or one, while there is only
  one) and no objection within a week, and you are in.
- **Maintainer:** after about three months as an active reviewer, the same way, with the agreement
  of the maintainers.
- You can also ask to be considered. Nobody is turned down without being told why.
- A role is paused after six months without activity and given back on request. It is removed for
  breaking the code of conduct.
- There must always be **at least two owners**, so the project survives one account being lost.

## How a change gets in

1. An issue describes the problem or idea. For anything non-trivial, a maintainer or reviewer agrees
   on the approach there first.
2. A pull request implements it. The automatic checks must pass.
3. A code owner approves it (`CODEOWNERS` says who). Saving, encryption, the updater, the build
   and the release files need a maintainer.
4. It is squashed into one commit on `main`. Nobody pushes to `main` directly.

While the team is too small for someone else to review, a maintainer may merge their own pull
request after the checks pass and after leaving it open for at least 48 hours for comments. This
exception ends once there are two maintainers.

## Findings about the game

A finding becomes code only once it is backed by a save (or a source that allows its use) and is
explained in the code with how sure it is. Unconfirmed vehicle builds are marked as trials in the
program. When findings conflict, the newer save evidence wins over older guesses.

## Releases

Any maintainer can make a release (see [MAINTAINING.md](MAINTAINING.md)). GitHub builds it from the
code on `main`, so no release depends on one person's computer, and anyone can check that a
release matches the code. The release starts as a draft. It reaches players only when a maintainer
publishes it, preferably after a second maintainer has looked at it.

## Decisions

Most decisions are made in the issue or pull request: if nobody objects within a few days, it goes
ahead. When maintainers disagree, they discuss it in the open and decide by majority. On a tie, the
change waits. Forks are always allowed under the licence, but they must not be presented as Neon
Tide or its releases.
