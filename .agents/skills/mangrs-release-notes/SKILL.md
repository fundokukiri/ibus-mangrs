---
name: mangrs-release-notes
description: Exact format and rules for the MăngRS internal logs under docs/internal/ (CHANGELOG.md and DEVLOG.md), the four-place version bump, and commit/PR/issue text. Use when updating or creating docs/internal/CHANGELOG.md or docs/internal/DEVLOG.md, cutting a release version, bumping the version, or writing a commit message, PR description, or issue text.
---

# MăngRS release notes

## Internal logs

`docs/internal/CHANGELOG.md` and `docs/internal/DEVLOG.md` are organized by release, newest first. Only rounds that change the
IME's code update the top release section of each file — features, bug fixes, additions and the
like; a round that only touches `.md` files (AGENTS.md, docs/internal/ARCHITECTURE.md, READMEs, the docs
themselves) is committed but never logged there. A new section is opened at the top only when a new
release starts. Sections of already-released versions are never edited. Each round adds only its own
relevant content, in the format its file already uses.

## CHANGELOG

One section per release version, newest first: `## [vX.Y.Z] - DD/MM/YYYY`.

- The version in that heading is always `Cargo.toml`'s `[package] version` — bump it there first,
  and rename the `[Unreleased]` heading to that version when the release is cut.
- Right under the heading, ONE summary paragraph describing the main user-visible changes in that
  release, then `Core: <core tag>` when the bamboo-core pin changes.
- Then sections in order — Added, Changed, Fixed (skip empty ones), each a bullet list.
- Every line says what the USER sees, never what the code does (skip refactors, renames,
  CI/test-only changes).
- Every entry must belong to the corresponding release version; do not create separate sections for
  individual code-change rounds.
- Describe bugs concretely — app, action, what they saw, example broken text like `toool` — then the
  cause/fix in one short sentence after a colon.
- Quote menu names, options, and file paths; end lines with the issue/PR number (#28).
- Plain language, no emoji, never invent changes; fixes not yet verified on real apps are marked as
  such.
- Detailed round-by-round debugging history goes to `docs/internal/DEVLOG.md`, not the changelog.
- Keep every entry short: what the user sees with one concrete example and the cause/fix in one
  clause — no implementation narrative, no test recitals.
- In `[Unreleased]`, when a later change supersedes an earlier entry, fold the older entry into the
  newer one instead of letting contradictory bullets coexist.
- No released section is ever dropped: a bump adds the new section and, in the same round,
  re-summarises the version it replaces (the previous release) into one brief paragraph; every older
  section is left exactly as it stands, so the file keeps the whole history while the version a
  reader is most likely to compare against stays short.

## DEVLOG

One section per release version, newest first: `## [vX.Y.Z] - DD/MM/YYYY`. Work not yet released
goes under `## [Unreleased]` at the top; rename it to the version when the release is cut. Create
the file on the first round. Each section serves as both a debugging history and the current work
handoff, containing:

- **Done & Verified:** What was done and successfully verified. One bullet per item, each starting
  with the round's `DD/MM HH:MM`.
- **Attempted but Not Achieved:** What was attempted but remains unresolved or unverified. Same
  bullet format.
- **Next Steps:** What should be done next, including pending decisions. Rewritten each round to the
  latest state.

Every section must close with these three parts in this exact order. After every debugging/code-change
round, update the top section: append bullets to the first two parts and rewrite Next Steps.

- A bullet stays short — a few lines: what changed, the measured evidence, the gates; the
  round-by-round narrative lives in that round's commit body, not here.
- When a later round supersedes an earlier `[Unreleased]` bullet, edit that bullet instead of
  appending a contradictory one; bullets of already-released versions are never modified.
- When a release is cut the `[Unreleased]` heading is simply renamed: nothing in that section is
  compressed, trimmed or rewritten afterwards, and a new `[Unreleased]` opens above it carrying only
  the items still open. The top section represents the current handoff state.

## Version bump

Every bump touches the same four places, in this order, before the commit:

1. `Cargo.toml` `[package] version`
2. `Cargo.lock` (updated by the next cargo run)
3. `data/system/ibus-mangrs.xml` `<version>`
4. `PKGBUILD` `pkgver` with `pkgrel=1` (`sha256sums` is `SKIP`, so nothing else in it changes)

A bump that misses one of them ships a binary, an IBus component and an Arch package that disagree
about the version.

## Commit

- Conventional Commits, imperative subject ≤72 chars.
- Body says what was wrong for the user and why the change fixes it, with measured numbers.
- One logical change per commit; every commit builds and passes `cargo test`.
- The repo is private and carries the internal docs: commit everything not covered by `.gitignore`
  — a GitHub Action syncs the public repo with its own filter.
- No AI trailer in commits; PR descriptions end with `Assisted-by: AI`.
- Push only to the `dev` branch, never without the user's approval.

## PRs and issue text

One concern per PR; CI green before review; state what was _not_ tested (desktops, X11/Wayland,
apps). Text stays short (<800 chars), problem first, every number says how it was measured, no AI
filler — and the human sending it can answer for every sentence.
