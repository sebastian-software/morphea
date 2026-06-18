#!/usr/bin/env python3
"""Documentation consistency checks for the Morphea planning corpus.

Run from the repository root. Checks:

1. ADR index completeness: every ADR file under ``docs/adr`` (except the
   ``0000-template.md`` template and ``README.md``) must be linked from the
   ``docs/adr/README.md`` index.
2. Dead internal links: every relative Markdown link target must resolve to an
   existing file.

Exits non-zero if any problem is found so it can gate CI. This exists because a
manual audit goes stale as soon as the docs grow; these two invariants are the
ones that broke between audit passes.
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


def main() -> int:
    problems = check_adr_index() + check_links()
    if problems:
        print("Documentation consistency check FAILED:")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("Documentation consistency check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
