"""Emit a schema-compatible empty AiProposalBundle.

This is a boundary smoke provider, not an AI model integration. It gives Python
research code a concrete artifact shape that the Rust CLI can validate.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path


SCHEMA_VERSION = "1.0.0"
PROVIDER_NAME = "morphea-empty-python-provider"
PROVIDER_VERSION = "0.1.0"


def build_bundle(input_id: str, input_path: Path | None = None) -> dict:
    metadata = {
        "purpose": "boundary_smoke",
        "ai_enabled": False,
    }
    if input_path is not None:
        metadata["input_path"] = str(input_path)

    return {
        "schema_version": SCHEMA_VERSION,
        "input_id": input_id,
        "provider": {
            "name": PROVIDER_NAME,
            "version": PROVIDER_VERSION,
            "model": None,
            "model_revision": None,
        },
        "proposals": [],
        "artifacts": [],
        "metadata": metadata,
    }


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Emit an empty Morphea AiProposalBundle JSON artifact."
    )
    parser.add_argument("--input-id", required=True, help="Input raster or fixture input ID.")
    parser.add_argument("--input", type=Path, help="Optional input raster path.")
    parser.add_argument("--output", required=True, type=Path, help="Output JSON path.")
    args = parser.parse_args()

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(build_bundle(args.input_id, args.input), indent=2) + "\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
