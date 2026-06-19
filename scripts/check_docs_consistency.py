#!/usr/bin/env python3
"""Documentation consistency checks for the Morphea planning corpus.

Run from the repository root. Checks:

1. ADR index completeness: every ADR file under ``docs/adr`` (except the
   ``0000-template.md`` template and ``README.md``) must be linked from the
   ``docs/adr/README.md`` index.
2. Dead internal links: every relative Markdown link target must resolve to an
   existing file.
3. ADR template shape: ADRs must use inline ``Status`` and ``Date`` metadata and
   include the required section headings in template order.
4. Current Golden fixture count references must match ``fixtures/golden``.

Exits non-zero if any problem is found so it can gate CI. This exists because a
manual audit goes stale as soon as the docs grow; these invariants are the ones
that broke between audit passes.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
ADR_DIR = REPO_ROOT / "docs" / "adr"
ADR_INDEX = ADR_DIR / "README.md"

LINK_RE = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
ADR_FILE_RE = re.compile(r"^[0-9]{4}-.*\.md$")
ADR_STATUS_RE = re.compile(
    r"^Status: (Proposed|Accepted|Superseded|Rejected)$", re.MULTILINE
)
ADR_DATE_RE = re.compile(r"^Date: \d{4}-\d{2}-\d{2}$", re.MULTILINE)
CURRENT_GOLDEN_COUNT_PATTERNS = [
    re.compile(r"\bcurrent committed seed contains (?P<count>\d+) Golden fixtures\b"),
    re.compile(r"\bcurrent (?P<count>\d+)-fixture Golden corpus\b"),
    re.compile(r"\bwith (?P<count>\d+)\s+Golden\s+fixtures\b"),
    re.compile(r"\ba (?P<count>\d+)-fixture Golden set\b"),
    re.compile(r"\bcreates (?P<count>\d+) Golden fixture bundles\b"),
]
ADR_REQUIRED_HEADINGS = [
    "## Context",
    "## Decision Drivers",
    "## Decision",
    "## Consequences",
    "## Alternatives Considered",
]
SKIP_DIRS = {".git", "target", "node_modules"}


def markdown_files() -> list[Path]:
    files = []
    for path in REPO_ROOT.rglob("*.md"):
        rel_parts = path.relative_to(REPO_ROOT).parts
        if any(part in SKIP_DIRS for part in rel_parts):
            continue
        files.append(path)
    return sorted(files)


def check_adr_index() -> list[str]:
    if not ADR_INDEX.exists():
        return [f"missing ADR index: {ADR_INDEX.relative_to(REPO_ROOT)}"]
    index_text = ADR_INDEX.read_text(encoding="utf-8")
    problems = []
    for adr in sorted(ADR_DIR.glob("*.md")):
        if not ADR_FILE_RE.match(adr.name) or adr.name.startswith("0000-"):
            continue
        if f"({adr.name})" not in index_text:
            problems.append(
                f"ADR not listed in docs/adr/README.md index: {adr.name}"
            )
    return problems


def adr_files() -> list[Path]:
    return sorted(
        adr
        for adr in ADR_DIR.glob("*.md")
        if ADR_FILE_RE.match(adr.name) and not adr.name.startswith("0000-")
    )


def check_adr_template() -> list[str]:
    problems = []
    for adr in adr_files():
        rel = adr.relative_to(REPO_ROOT)
        text = adr.read_text(encoding="utf-8")
        if not ADR_STATUS_RE.search(text):
            problems.append(f"ADR missing inline status: {rel}")
        if not ADR_DATE_RE.search(text):
            problems.append(f"ADR missing ISO date: {rel}")
        if re.search(r"^## Status$", text, re.MULTILINE):
            problems.append(
                f"ADR uses section status instead of inline status: {rel}"
            )

        positions = []
        for heading in ADR_REQUIRED_HEADINGS:
            match = re.search(rf"^{re.escape(heading)}$", text, re.MULTILINE)
            if not match:
                problems.append(f"ADR missing required heading {heading!r}: {rel}")
                continue
            positions.append((heading, match.start()))

        ordered_positions = [index for _, index in positions]
        if ordered_positions != sorted(ordered_positions):
            expected = " -> ".join(ADR_REQUIRED_HEADINGS)
            problems.append(f"ADR headings out of template order: {rel} ({expected})")
    return problems


def check_links() -> list[str]:
    problems = []
    for md in markdown_files():
        text = md.read_text(encoding="utf-8")
        for match in LINK_RE.finditer(text):
            target = match.group(1).strip()
            if target.startswith(("http://", "https://", "#", "mailto:")):
                continue
            path_part = target.split("#", 1)[0].strip()
            if not path_part:
                continue
            resolved = (md.parent / path_part).resolve()
            if not resolved.exists():
                problems.append(
                    f"dead link in {md.relative_to(REPO_ROOT)}: {target}"
                )
    return problems


def golden_fixture_count() -> int:
    golden_dir = REPO_ROOT / "fixtures" / "golden"
    return sum(1 for path in golden_dir.iterdir() if path.is_dir())


def check_current_golden_fixture_counts() -> list[str]:
    expected_count = golden_fixture_count()
    problems = []
    for md in markdown_files():
        text = md.read_text(encoding="utf-8")
        for pattern in CURRENT_GOLDEN_COUNT_PATTERNS:
            for match in pattern.finditer(text):
                documented_count = int(match.group("count"))
                if documented_count != expected_count:
                    rel = md.relative_to(REPO_ROOT)
                    snippet = " ".join(match.group(0).split())
                    problems.append(
                        f"stale Golden fixture count in {rel}: "
                        f"{documented_count} != {expected_count} ({snippet!r})"
                    )
    return problems


def main() -> int:
    problems = (
        check_adr_index()
        + check_adr_template()
        + check_links()
        + check_current_golden_fixture_counts()
    )
    if problems:
        print("Documentation consistency check FAILED:")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("Documentation consistency check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
