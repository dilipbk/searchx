# Ferrolight handoff (2026-12-07, ~15:20 UTC)

Repository: `dilipbk/searchx` (the product is Ferrolight). This document replaces the many earlier cloud sessions, so they can be archived or deleted. Everything below that matters is already on GitHub. This file only says where to find it and what was still in progress when it was written.

## Read first (already in the repo, not repeated here)

- `CLAUDE.md`: working rules (test-first, CI green on all three OSes before review, commit author settings, licences, no network beyond ADR 0006).
- `CONTEXT.md`: the glossary. Use its terms exactly.
- `docs/FEATURES.md` (v1 / Next / Later), `docs/adr/`, `docs/PERFORMANCE.md` (targets and measured Mac runs), `docs/RELEASING.md`.
- `macos/README.md`, `windows/README.md` (build, test, and the **"Check on a real PC"** checklist).

## Where things stand

- **macOS v1** is built and merged. Unsigned preview `v0.1.0` is on GitHub Releases (tag at `e5734b1`). Recent macOS work: Results list drawn with NSTableView ([#69](https://github.com/dilipbk/searchx/pull/69), closed issue #45), no processor use while hidden ([#70](https://github.com/dilipbk/searchx/pull/70), closed #44), plus four published measured runs in `docs/PERFORMANCE.md`.
- **Windows piece 1** is merged: core DLL with C# bindings ([#61](https://github.com/dilipbk/searchx/pull/61)), the app with notification-area icon, Alt+Space and panel ([#62](https://github.com/dilipbk/searchx/pull/62), [#67](https://github.com/dilipbk/searchx/pull/67)), and installed apps from Start ([#66](https://github.com/dilipbk/searchx/pull/66)). This closed issue #50.
- **Open backlog:** Windows pieces 2–8 are issues [#51](https://github.com/dilipbk/searchx/issues/51) to [#57](https://github.com/dilipbk/searchx/issues/57), in order. [#39](https://github.com/dilipbk/searchx/issues/39) is the signed macOS release (Developer ID and notarisation), which needs the owner's Apple account.

## In progress when this was written

Check each item on GitHub first. The sessions may have moved on after this was written.

1. **Windows piece 2 (#51): file and folder index for the user folder.**
   - Branch `claude/windows-2-index`, 2 commits ahead of `main`: `e89e3d7` (index the user folder by its own rules, watched without AppData) and `61ed201` (find and open files and folders from the Windows panel). 35 files changed.
   - CI run [47853015165](https://github.com/dilipbk/searchx/actions/runs/47853015165) was queued. No PR yet.
   - Next: wait for CI to be green on all jobs, open the screenshots and check them, then open a PR that closes #51.
   - The session had planned README updates. Check that `windows/README.md` covers the index and adds real-PC checks for it.
   - Session `session_018MBqTD9a7Dsxk2knazmvZR` (child of "Next steps", `session_018MBqTBn2Y1BLgFkqu8Vx3K`).

2. **[PR #71](https://github.com/dilipbk/searchx/pull/71): fix the Windows ARM64 self-check failing in CI.** This also fails on `main`.
   - Branch `claude/relaxed-ramanujan-255stw`, 1 commit: `8dcac6b` ("Keep Windows Search and Start out of the foreground before the ARM64 self-check"). Only `windows/` CI setup changed (1 file, +37).
   - All checks were green when this was written, including `Windows (arm64)`.
   - Next: the owner merges it.
   - Session `session_018MBqT96tXFQfcczm7jVLnc`.

3. **[PR #68](https://github.com/dilipbk/searchx/pull/68): check the notification-area menu pictures inside a menu's inset.**
   - Branch `claude/kind-allen-qklq70`, 2 commits.
   - All checks are green except `Windows (arm64)`, which is the failure #71 fixes.
   - Next: after #71 merges, merge `main` into this branch, confirm green, and ask the owner to merge.
   - No session is watching it any more.

4. **Branch `claude/adoring-gauss-tn9uwn`** has 1 commit not on `main`: `88a0477`, "Find the panel's edges that show what is behind it, and look at its frame".
   - The Windows app session told the owner to delete this branch after #67 merged.
   - Before deleting, confirm with the owner that this commit isn't needed.

**CI note:** GitHub's macOS runners were short of capacity today. Jobs were cancelled after 20 minutes with no runner. A cancelled macOS job is not a failure. Re-run it:

```bash
gh api -X POST repos/dilipbk/searchx/actions/runs/RUN_ID/rerun-failed-jobs
```

## Waiting on the owner

- Run the **"Check on a real PC"** list in `windows/README.md` on Windows 11, using the `Ferrolight-Windows-x64` CI artifact. Do it again after #51 merges.
- Decide whether to delete `claude/adoring-gauss-tn9uwn` (item 4).
- #39 needs an Apple Developer ID. Nothing more can be done there until the owner has one.
- Optional cleanup. Branches not merged into `main` and probably stale:
  - `piece-1a-core`, `piece-1b-macos-app`: superseded early work.
  - `claude/inspiring-gauss-u61obz`: early CI.
  - `claude/laughing-albattani-mp46vw`: a research addendum.
  - `claude/trusting-pasteur-k5djet`: a Scope chip with Tab completion. Check it against #54 before deleting.

  About 40 other remote branches are fully merged and can be deleted.

## Suggested next steps for the new session

1. Finish items 1–3 above, in the order 2, 3, 1. #71 (the ARM64 fix) unblocks green CI for everything else.
2. Then start [#52](https://github.com/dilipbk/searchx/issues/52) (Windows piece 3: Picks, Frecency, Affinity, forgetting). Use one branch and one PR per issue, built test-first.
3. Use the merged Windows PRs (#61, #62, #66, #67) as the pattern to follow: C# over `ferrolight-ffi`, self-check and screenshots in CI, real-PC checks in `windows/README.md`. Per ADR 0004, ranking, filtering and memory stay in the Rust core.

## Suggested skills

- `mattpocock-skills:tdd`: required. All code is built test-first.
- `mattpocock-skills:domain-modeling`: when touching `CONTEXT.md` terms or writing an ADR.
- `mattpocock-skills:diagnosing-bugs`: for CI failures like the ARM64 self-check.
- `mattpocock-skills:resolving-merge-conflicts`: branches often need `main` merged in before review.
- `mattpocock-skills:code-review`: review a branch against its issue before asking the owner for review.
- `mattpocock-skills:writing-for-agents`: only if editing `CLAUDE.md`.

## Old sessions

Every Ferrolight session apart from the three in-progress ones above is done. Its results are merged PRs or closed issues. It is safe to archive all of them once items 1 and 2 are pushed, which they are as of this writing (#51's work is on its branch; the ARM64 fix is PR #71). Archived sessions from an older, unrelated project are also in the list. They don't affect this repository.
