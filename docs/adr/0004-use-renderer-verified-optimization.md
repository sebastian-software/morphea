# ADR 0004: Use Renderer-Verified Optimization as the Primary Visual Gate

Status: Accepted
Date: 2026-06-17

## Context

The engine has competing goals: high shape fidelity, editability, low node count, useful primitives, and sensible layering. These goals cannot be optimized by tracing alone.

Candidate SVG scenes need to be evaluated according to how closely they reproduce the source image while also preserving editable structure.

## Decision Drivers

- Candidate reconstructions can be visually similar while differing strongly in editability and topology.
- Rendering provides a common comparison target for paths, primitives, layers, strokes, and fallbacks.
- Shape fidelity should dominate because visually poor output is unacceptable on high-quality inputs.
- Structural metrics are still required because render parity alone cannot prove intended construction.

## Decision

Use a renderer-in-the-loop optimization process as the primary visual gate for candidate SVG scenes.

Each candidate scene should be rendered and compared against the original raster input. The scoring function should combine visual error, topology error, color error, edge error, node cost, primitive cost, layer complexity, and raster fallback cost.

Shape fidelity should dominate. Editability should break ties or guide simplification when candidates are visually close.

This ADR is refined by ADR 0024 and ADR 0025: render comparison is the primary visual gate, but it is not the only quality gate, and render-equivalent constructions require non-render evidence and confidence reporting.

## Consequences

The engine can compare very different representations, such as a free path, a circle primitive, or a layered reconstruction, using a common objective.

This makes the system more testable because quality can be measured through render differences and structural metrics.

It also adds computational cost and requires a reliable SVG rendering and comparison stack.

Render-verifiable metrics and construction-only metrics must be separated in reports when the raster cannot prove the intended construction.

## Alternatives Considered

- One-pass tracing and simplification: rejected because it cannot reliably infer layering, primitives, or occluded full shapes.
- Pure semantic reconstruction: rejected because plausible semantics can still produce visibly wrong output.
