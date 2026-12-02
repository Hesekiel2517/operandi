# Code review checklist

What a reviewer (person or agent) checks on every pull request, the
maintainer's own included. The rules behind it are "Code style" in
[CONTRIBUTING.md](../CONTRIBUTING.md#code-style) and the "Code" section
of [AGENTS.md](../AGENTS.md).

Review only what the pull request adds or changes. Old code nearby that
breaks a rule isn't the contributor's job to fix.

## How to word it

- Be kind and specific: quote the line, say which rule, suggest the fix.
  "This number could be a named constant, e.g. `HANDLE_HIT_PX`" beats
  "magic number".
- Mark each point **must fix** (blocks the merge) or **suggestion**
  (contributor's choice). Style points are suggestions unless CI fails or
  the code is hard to follow without the change.
- Group small points into one comment instead of ten.

## Style

- [ ] **Function size.** CI's "Function size" step is green. A function
      close to 150 code lines that will obviously grow next time: suggest
      splitting it now.
- [ ] **Allowlist only shrinks.** `scripts/function-size-allowlist.txt`
      changes only by removing lines or lowering numbers (or moving a line
      to a function's new file). CI checks this; flag any line that was
      added or raised anyway.
- [ ] **Split when touched.** A PR that edits an allowlisted function
      should be either the split itself (no behaviour change, old-vs-new
      check, allowlist line lowered) or stacked on a split that already
      landed. A split that also sneaks in a behaviour change gets split in
      two. The `urgent-fix` label (crash, lost work, regression blocking
      testing) lets a fix go first: ask for the follow-up split.
- [ ] **Shrunk a giant?** If CI printed "some listed functions shrank or
      moved", ask for `python3 scripts/function-size.py --update` so the
      allowlist follows.
- [ ] **Named numbers.** Tolerances, pixel sizes, limits, colours, timings
      and tuning values are named constants with a comment on where they
      come from. Fine as bare numbers: 0, 1, 2, 0.5, -1, spelled-out unit
      conversions, indexes into short fixed arrays, test data.
- [ ] **One job per function.** Working something out, changing the scene
      and drawing / handling input are separate. Geometry and commands sit
      in `operandi-core`; the app only translates input and draws.
- [ ] **Names say what, comments say why.** No `tmp2`, `do_stuff`, `flag`;
      comments explain decisions and units, not the obvious.
- [ ] **No copy-paste.** A block repeated three times is a function.
- [ ] **No new `unwrap()` on user-reachable paths.** User errors return
      errors, not panics. `unsafe` has a written safety reason.

## Project rules (quick pass)

- [ ] Signed-off commits (DCO), and nothing from Modo or other closed
      applications ([CLEAN_ROOM.md](CLEAN_ROOM.md)).
- [ ] A new tool or command lives in its own file, with one sorted line
      per shared list.
- [ ] A new command has a class (undoable, UI, side effect or quiet).
- [ ] Tests for the change, including undo/redo and save/reopen where they
      apply; an interactive tool is in `tool_speed_guard_tests.rs`.
- [ ] UI changes cite UI bible rules (UIC-nn) and ship their User Guide
      page (UIC-300), or say "no docs needed".
- [ ] New icons are from the icon studio, or marked "placeholder icon".
- [ ] New dependencies are in `docs/DEPENDENCIES.md` with a GPL-compatible
      licence.
- [ ] An area README is updated if the change moved, renamed or added that
      area's main files ([START_HERE.md](START_HERE.md), section 8).
