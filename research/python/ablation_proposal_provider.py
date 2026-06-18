"""Emit a concrete report-only AiProposalBundle for ablation wiring.

This is not a model integration. It creates one deterministic proposal so the
Rust evaluator can exercise non-empty deterministic-plus-AI report paths.
"""

from __future__ import annotations

import argparse
import json
from collections.abc import Sequence
from pathlib import Path


SCHEMA_VERSION = "1.0.0"
PROVIDER_NAME = "morphea-ablation-python-provider"
PROVIDER_VERSION = "0.1.0"
PROPOSAL_TYPES = ("mask", "grouping", "primitive", "layer", "repair", "material")


def proposal_metadata(proposal_type: str) -> dict:
    metadata = {
        "mode": "report_only_ablation_input",
        "accepted_by_core": False,
    }
    metadata.update(
        {
            "mask": {
                "hypothesis": "visible_mask_prior",
                "proposal_family": "mask_prior",
            },
            "grouping": {
                "hypothesis": "same_color_repetition_group",
                "proposal_family": "grouping_hint",
            },
            "primitive": {
                "hypothesis": "primitive_prior",
                "proposal_family": "primitive_prior",
                "primitive_kind": "rectangle",
            },
            "layer": {
                "hypothesis": "layer_order_prior",
                "proposal_family": "layer_hint",
            },
            "repair": {
                "hypothesis": "repair_suggestion",
                "proposal_family": "repair_hint",
                "operation_type": "annotate_uncertainty",
            },
            "material": {
                "hypothesis": "deferred_material_hint",
                "proposal_family": "material_hint",
                "strategy": "defer_material",
            },
        }[proposal_type]
    )
    return metadata


def build_bundle(
    input_id: str,
    proposal_id: str,
    proposal_type: str,
    confidence: float,
    candidate_svg: Path | None = None,
    input_path: Path | None = None,
    mask_artifacts: Sequence[Path] | None = None,
    feature_artifacts: Sequence[Path] | None = None,
) -> dict:
    proposal_artifacts = []
    if candidate_svg is not None:
        proposal_artifacts.append(
            {
                "kind": "vectorized_svg",
                "path": str(candidate_svg.resolve()),
                "width": None,
                "height": None,
                "sha256": None,
            }
        )
    for feature_artifact in feature_artifacts or []:
        proposal_artifacts.append(
            {
                "kind": "dense_feature_map",
                "path": str(feature_artifact.resolve()),
                "width": None,
                "height": None,
                "sha256": None,
            }
        )
    for mask_artifact in mask_artifacts or []:
        proposal_artifacts.append(
            {
                "kind": "mask_raster",
                "path": str(mask_artifact.resolve()),
                "width": None,
                "height": None,
                "sha256": None,
            }
        )
    metadata = {
        "purpose": "concrete_ablation_smoke",
        "ai_enabled": False,
        "report_only": True,
        "proposal_type": proposal_type,
    }
    if input_path is not None:
        metadata["input_path"] = str(input_path)
    if mask_artifacts:
        metadata["mask_artifact_count"] = len(mask_artifacts)
    if feature_artifacts:
        metadata["feature_artifact_count"] = len(feature_artifacts)

    return {
        "schema_version": SCHEMA_VERSION,
        "input_id": input_id,
        "provider": {
            "name": PROVIDER_NAME,
            "version": PROVIDER_VERSION,
            "model": None,
            "model_revision": None,
        },
        "proposals": [
            {
                "proposal_id": proposal_id,
                "proposal_type": proposal_type,
                "source": "python_provider",
                "confidence": confidence,
                "targets": [
                    {
                        "target_id": "visible_shape_000",
                        "kind": "mask",
                    },
                    {
                        "target_id": "visible_shape_001",
                        "kind": "mask",
                    },
                ],
                "artifacts": proposal_artifacts,
                "metadata": proposal_metadata(proposal_type),
            }
        ],
        "artifacts": [],
        "metadata": metadata,
    }


def confidence_ratio(value: str) -> float:
    confidence = float(value)
    if confidence < 0.0 or confidence > 1.0:
        raise argparse.ArgumentTypeError("confidence must be in [0, 1]")
    return confidence


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Emit a non-empty Morphea AiProposalBundle JSON artifact."
    )
    parser.add_argument("--input-id", required=True, help="Input raster or fixture input ID.")
    parser.add_argument("--input", type=Path, help="Optional input raster path.")
    parser.add_argument("--output", required=True, type=Path, help="Output JSON path.")
    parser.add_argument(
        "--proposal-id",
        default=None,
        help="Stable proposal identifier.",
    )
    parser.add_argument(
        "--proposal-type",
        choices=PROPOSAL_TYPES,
        default="grouping",
        help="Report-only proposal type to emit.",
    )
    parser.add_argument(
        "--confidence",
        default=0.62,
        type=confidence_ratio,
        help="Proposal confidence ratio in [0, 1].",
    )
    parser.add_argument(
        "--candidate-svg",
        type=Path,
        help="Optional candidate SVG artifact to verify through Rust scoring.",
    )
    parser.add_argument(
        "--mask-artifact",
        action="append",
        default=[],
        type=Path,
        help="Optional PNG mask artifact to attach to the proposal. Repeatable.",
    )
    parser.add_argument(
        "--feature-artifact",
        action="append",
        default=[],
        type=Path,
        help="Optional JSON dense feature map artifact to attach. Repeatable.",
    )
    args = parser.parse_args()
    proposal_id = args.proposal_id or f"proposal_{args.proposal_type}_000"

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(
            build_bundle(
                args.input_id,
                proposal_id,
                args.proposal_type,
                args.confidence,
                args.candidate_svg,
                args.input,
                args.mask_artifact,
                args.feature_artifact,
            ),
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
