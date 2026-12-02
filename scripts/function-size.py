#!/usr/bin/env python3
"""Function size check: no new giant functions, and the old ones only shrink.

Every Rust function outside test code may be at most LIMIT lines long,
counting only lines with code on them (blank lines and comment-only lines
are free, so explaining a function never costs anything). Functions that
were already longer on 2026-12-01 are listed in the allowlist
(scripts/function-size-allowlist.txt) with the size they had then; each
may stay at or under that size, never grow.

Why a script and not clippy's `too_many_lines`: clippy has one limit for
everyone, so the old giants would each need an `#[allow]`, and once allowed
a function can grow without bound. This script remembers each giant's size.

    scripts/function-size.py                  # list the longest functions
    scripts/function-size.py --check          # CI: fail on a new or grown giant
    scripts/function-size.py --check --base origin/main
                                              # ...and on an allowlist line that
                                              # was added or raised against main
    scripts/function-size.py --update         # shrink the allowlist to today's
                                              # sizes (never adds or raises a line)
    scripts/function-size.py --self-test      # check the scanner on small samples

Shrinking a giant? Run `--update` and commit the allowlist with it, so the
function can't grow back. Moving a function to another file (a split) is
fine: `--check` follows it by name, and `--update` moves its line.

It is a text scan (no build), like scripts/area-deps.py, and takes a few
seconds. Test code is left out: `tests/` folders, `*_tests.rs`, `tests.rs`,
`#[cfg(test)]` modules and `#[test]` functions. Long tables of test cases
are fine. A nested `fn` counts on its own and also inside its parent.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from bisect import bisect_right
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ALLOWLIST = REPO / "scripts" / "function-size-allowlist.txt"
ALLOWLIST_REL = "scripts/function-size-allowlist.txt"

# Code lines a function may have. Two screens of code: long enough for an
# egui panel or a tool's big `match`, short enough that a reader can hold
# the whole function in their head. Clippy's own default is 100; lower
# this toward it once the giants are split (doing so adds allowlist lines,
# which is the maintainer's call).
LIMIT = 150

SCAN_DIRS = ("crates", "kits", "tools")
SKIP_PARTS = {"target", "vendor", "node_modules"}

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
FN_RE = re.compile(r"\bfn\s+(" + IDENT + r")")
CFG_TEST_MOD_RE = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+" + IDENT + r"\s*\{")
# Attributes (and visibility/qualifiers) directly in front of an `fn`.
ATTRS_BEFORE_RE = re.compile(
    r"((?:#\s*\[[^\]]*\]\s*)*)(?:pub(?:\s*\([^)]*\))?\s+)?(?:(?:const|async|unsafe|extern(?:\s+\"[^\"]*\")?)\s+)*$"
)
# How far back from an `fn` to look for its attributes, in characters.
ATTR_WINDOW = 400
TEST_ATTR_RE = re.compile(r"#\s*\[\s*(?:test|cfg\s*\(\s*test\s*\)|[A-Za-z_:]*::test)\b")


# --------------------------------------------------------------------------
# Lexing (same rules as scripts/area-deps.py's strip_rust)
# --------------------------------------------------------------------------


# The next place a comment or literal could start.
TOKEN_RE = re.compile(r"//|/\*|(?<![A-Za-z0-9_])b?r#*\"|b?\"|'")
RAW_STR_RE = re.compile(r"b?r(#*)\"")
CHAR_RE = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'")
BLOCK_RE = re.compile(r"/\*|\*/")
NOT_NEWLINE_RE = re.compile(r"[^\n]")
NEWLINE_RE = re.compile(r"\n")


def blank_spans(text: str) -> tuple:
    """(comment spans, literal spans) as (start, end) index pairs, using the
    same rules as scripts/area-deps.py's strip_rust. Lifetimes (`'a`) are
    not literals."""
    comments, literals = [], []
    i, n = 0, len(text)
    while True:
        m = TOKEN_RE.search(text, i)
        if not m:
            break
        i, tok = m.start(), m.group()
        if tok == "//":
            j = text.find("\n", i)
            j = n if j < 0 else j
            comments.append((i, j))
        elif tok == "/*":
            depth, j = 1, i + 2
            while depth:
                b = BLOCK_RE.search(text, j)
                if not b:
                    j = n
                    break
                depth += 1 if b.group() == "/*" else -1
                j = b.end()
            comments.append((i, j))
        elif tok == "'":
            c = CHAR_RE.match(text, i)
            if not c:
                i += 1
                continue
            j = c.end()
            literals.append((i, j))
        elif tok.endswith('"') and "r" in tok:
            hashes = RAW_STR_RE.match(text, i).group(1)
            j = text.find('"' + hashes, m.end())
            j = n if j < 0 else j + 1 + len(hashes)
            literals.append((i, j))
        else:
            j = m.end()
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            j += 1
            literals.append((i, j))
        i = j
    return comments, literals


def blanked(text: str, spans: list) -> str:
    """`text` with every span turned into spaces, newlines kept."""
    parts, at = [], 0
    for a, b in sorted(spans):
        parts.append(text[at:a])
        parts.append(NOT_NEWLINE_RE.sub(" ", text[a:b]))
        at = b
    parts.append(text[at:])
    return "".join(parts)


def strip_rust(text: str, literals: bool = True) -> str:
    """Replace comments (and, with `literals`, string and char literals) with
    spaces, keeping newlines so line numbers stay put."""
    comments, lits = blank_spans(text)
    return blanked(text, comments + lits if literals else comments)


def match_brace(text: str, open_at: int) -> int:
    """Index just past the brace that closes the one at `open_at`."""
    depth = 0
    for k in range(open_at, len(text)):
        if text[k] == "{":
            depth += 1
        elif text[k] == "}":
            depth -= 1
            if depth == 0:
                return k + 1
    return len(text)


def body_start(code: str, at: int) -> int:
    """Index of the `{` opening the body of the fn whose name ends at `at`,
    or -1 for a bodiless declaration (`fn f();` in a trait)."""
    depth = 0
    for k in range(at, len(code)):
        c = code[k]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif depth == 0 and c == ";":
            return -1
        elif depth == 0 and c == "{":
            return k
    return -1


# --------------------------------------------------------------------------
# Measuring
# --------------------------------------------------------------------------


def is_test_file(rel: str) -> bool:
    parts = rel.split("/")
    name = parts[-1]
    return "tests" in parts[:-1] or name.endswith("_tests.rs") or name == "tests.rs"


def measure_text(text: str) -> list:
    """(name, code lines, first line number) for every non-test fn with a body."""
    comments, lits = blank_spans(text)
    code = blanked(text, comments + lits)
    no_comments = blanked(text, comments)
    line_starts = [0] + [m.end() for m in NEWLINE_RE.finditer(text)]
    # running count of lines with code on them, by line index
    counted = [0]
    for line in no_comments.split("\n"):
        counted.append(counted[-1] + (1 if line.strip() else 0))

    test_spans = []
    for m in CFG_TEST_MOD_RE.finditer(code):
        test_spans.append((m.start(), match_brace(code, m.end() - 1)))

    out = []
    for m in FN_RE.finditer(code):
        if any(a <= m.start() < b for a, b in test_spans):
            continue
        attrs = ATTRS_BEFORE_RE.search(code[max(0, m.start() - ATTR_WINDOW) : m.start()])
        if attrs and TEST_ATTR_RE.search(attrs.group(1) or ""):
            continue
        open_at = body_start(code, m.end())
        if open_at < 0:
            continue
        end = match_brace(code, open_at)
        first = bisect_right(line_starts, m.start()) - 1
        last = bisect_right(line_starts, end - 1) - 1
        out.append((m.group(1), counted[last + 1] - counted[first], first + 1))
    return out


def scan(root: Path = REPO) -> list:
    """(path, name, lines, line number) for every non-test fn in the repo."""
    found = []
    for top in SCAN_DIRS:
        for p in sorted((root / top).rglob("*.rs")):
            rel = p.relative_to(root).as_posix()
            if SKIP_PARTS.intersection(p.parts) or is_test_file(rel):
                continue
            text = p.read_text(encoding="utf-8", errors="replace")
            for name, n, line in measure_text(text):
                found.append((rel, name, n, line))
    return found


def giants(found: list) -> dict:
    """{(path, name): (lines, line number)} for functions over LIMIT. Same-named
    functions in one file (`new` in two impls) share the largest size."""
    out = {}
    for rel, name, n, line in found:
        if n > LIMIT and n > out.get((rel, name), (0, 0))[0]:
            out[(rel, name)] = (n, line)
    return out


# --------------------------------------------------------------------------
# Allowlist
# --------------------------------------------------------------------------

HEADER = f"""\
# Functions longer than the limit ({LIMIT} code lines) on 2026-12-01, with
# the size each may not grow past. Written by scripts/function-size.py
# --update, which only lowers or removes lines. Never add a line or raise a
# number: split the function instead (CONTRIBUTING.md, "Code style").
# Format: <max code lines> <file> <fn name>, sorted by file.
"""


def parse_allowlist(text: str) -> dict:
    out = {}
    for ln in text.splitlines():
        ln = ln.strip()
        if not ln or ln.startswith("#"):
            continue
        size, rel, name = ln.split()
        out[(rel, name)] = int(size)
    return out


def write_allowlist(entries: dict) -> None:
    lines = [f"{size} {rel} {name}" for (rel, name), size in sorted(entries.items())]
    ALLOWLIST.write_text(HEADER + "\n".join(lines) + "\n")


def match_moves(big: dict, allow: dict):
    """Pair giants that aren't listed at their file with listed entries whose
    file no longer has that function (it moved in a split). Returns
    {(path, name): listed key}."""
    gone = [k for k in allow if k not in big]
    moves = {}
    for key in sorted(big):
        if key in allow:
            continue
        for g in gone:
            if g[1] == key[1] and g not in moves.values():
                moves[key] = g
                break
    return moves


def check(found: list, allow: dict) -> list:
    """Problems: new giants and listed functions that grew."""
    big = giants(found)
    moves = match_moves(big, allow)
    problems = []
    for key, (n, line) in sorted(big.items()):
        listed = allow.get(key) or allow.get(moves.get(key))
        where = f"{key[0]}:{line} fn {key[1]}"
        if listed is None:
            problems.append(f"{where} has {n} code lines; the limit is {LIMIT}. Split it into smaller functions.")
        elif n > listed:
            problems.append(f"{where} grew to {n} code lines; the allowlist caps it at {listed}. "
                            "Split it instead of growing it.")
    return problems


def shrunk(found: list, allow: dict) -> dict:
    """The allowlist with every line lowered to today's size, gone functions
    dropped and moved functions re-filed. Never adds or raises a line."""
    big = giants(found)
    moves = match_moves(big, allow)
    out = {}
    for key, (n, _) in big.items():
        listed = allow.get(key) or allow.get(moves.get(key))
        if listed is not None:
            out[key] = min(n, listed)
    return out


def check_against_base(allow: dict, base: str) -> list:
    """Allowlist lines added or raised compared with `base`'s copy."""
    try:
        old_text = subprocess.run(
            ["git", "show", f"{base}:{ALLOWLIST_REL}"], cwd=REPO,
            capture_output=True, text=True, check=True,
        ).stdout
    except (subprocess.CalledProcessError, FileNotFoundError):
        print(f"note: no allowlist at {base}; skipping the added-or-raised check")
        return []
    old = parse_allowlist(old_text)
    # Lines that left their file may reappear once under another file
    # (a split moved the function); each old line covers one move.
    moved_from = [k for k in old if k not in allow]
    problems = []
    for key, size in sorted(allow.items()):
        before = old.get(key)
        if before is None:
            src = next((k for k in moved_from if k[1] == key[1]), None)
            if src is not None:
                moved_from.remove(src)
                before = old[src]
        if before is None:
            problems.append(f"allowlist line added: {size} {key[0]} {key[1]}. "
                            "New long functions must be split, not listed.")
        elif size > before:
            problems.append(f"allowlist line raised from {before} to {size}: {key[0]} {key[1]}.")
    return problems


# --------------------------------------------------------------------------


def self_test() -> int:
    src = '''
fn short() {
    let s = "fn fake() {";   // fn also_fake() {
    /* fn nope() { */
}

trait T { fn decl(&self); fn with_body(&self) { one(); } }

fn spans_string() {
    let s = "line one
line two";

    // a comment line
    x();
}

#[cfg(test)]
mod tests {
    fn helper() { a(); }
}

#[test]
fn a_test() { b(); }

fn generic<'a, T: Fn(u8) -> [u8; 2]>(x: &'a T) -> Vec<u8> where T: Copy {
    let c = '{';
    y();
}
'''
    got = {name: n for name, n, _ in measure_text(src)}
    assert got == {"short": 3, "with_body": 1, "spans_string": 5, "generic": 4}, got
    found = [("a.rs", "big", LIMIT + 10, 1), ("b.rs", "moved", LIMIT + 5, 1), ("a.rs", "new_one", LIMIT + 1, 9)]
    allow = {("a.rs", "big"): LIMIT + 20, ("c.rs", "moved"): LIMIT + 5, ("a.rs", "gone"): LIMIT + 3}
    probs = check(found, allow)
    assert len(probs) == 1 and "new_one" in probs[0], probs
    assert shrunk(found, allow) == {("a.rs", "big"): LIMIT + 10, ("b.rs", "moved"): LIMIT + 5}, shrunk(found, allow)
    grew = check([("a.rs", "big", LIMIT + 30, 1)], allow)
    assert len(grew) == 1 and "grew" in grew[0], grew
    print("function-size self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--check", action="store_true", help="fail on a new or grown long function")
    ap.add_argument("--base", metavar="REV", help="with --check: also fail on allowlist lines added or raised since REV")
    ap.add_argument("--update", action="store_true", help="lower the allowlist to today's sizes")
    ap.add_argument("--write-allowlist", action="store_true",
                    help="list every long function as it is today (one-time setup; the maintainer's call)")
    ap.add_argument("--top", type=int, default=30, help="how many to list without --check (default 30)")
    ap.add_argument("--self-test", action="store_true", help="check the scanner on small samples")
    args = ap.parse_args()

    if args.self_test:
        return self_test()

    found = scan()
    allow = parse_allowlist(ALLOWLIST.read_text()) if ALLOWLIST.exists() else {}

    if args.write_allowlist:
        write_allowlist({k: n for k, (n, _) in giants(found).items()})
        print(f"wrote {ALLOWLIST_REL}")
        return 0

    if args.update:
        new = shrunk(found, allow)
        write_allowlist(new)
        dropped = len(allow) - len(new)
        lowered = sum(1 for k, v in new.items() if v < allow.get(k, v))
        print(f"{ALLOWLIST_REL}: {len(new)} lines, {dropped} removed, {lowered} lowered")
        return 0

    if args.check:
        problems = check(found, allow)
        if args.base:
            problems += check_against_base(allow, args.base)
        for p in problems:
            print(f"error: {p}")
        tighter = shrunk(found, allow)
        if tighter != allow:
            print(f"note: some listed functions shrank or moved. Run scripts/function-size.py --update "
                  f"and commit {ALLOWLIST_REL} so they can't grow back.")
        print(f"function-size: {len(found)} functions, limit {LIMIT} code lines, "
              f"{len(allow)} allowlisted, {len(problems)} problems.")
        return 1 if problems else 0

    for rel, name, n, line in sorted(found, key=lambda f: -f[2])[: args.top]:
        mark = "" if n <= LIMIT else f"  (allowlist {allow.get((rel, name), 'none')})"
        print(f"{n:6} {rel}:{line} fn {name}{mark}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
