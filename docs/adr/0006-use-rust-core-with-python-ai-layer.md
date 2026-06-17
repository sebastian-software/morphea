# ADR 0006: Use a Rust Core with a Python AI Layer

Status: Accepted
Date: 2026-06-17

## Context

Morphea needs two very different implementation environments.

The deterministic vectorization engine needs performance, reproducibility, predictable packaging, strong data modeling, parallelism, and a path toward CLI, server, and possibly WebAssembly usage. This includes raster normalization, segmentation, graph construction, contour extraction, primitive fitting, layer inference, rendering, SVG export, and metrics.

The AI and research layer needs fast access to the current vision ecosystem: PyTorch, SAM-family models, DINO-style dense features, GroundingDINO-style models, notebooks, experimental checkpoints, and rapid iteration.

Using one runtime for both would force a poor tradeoff: Python would make the core harder to package and optimize, while Rust would make AI research slower and more brittle.

## Decision Drivers

- Keep the deterministic core fast, reproducible, packageable, and suitable for CLI/server/WASM paths.
- Use the Python ecosystem for current AI segmentation, dense features, training, and notebooks.
- Ensure AI remains optional and rejectable instead of becoming a required runtime dependency.
- Make the Rust/Python boundary explicit enough to test, version, and replace.

## Decision

Use Rust for the deterministic Morphea engine core and Python for AI/research proposal providers.

Rust owns:

- raster input normalization
- palette, alpha, antialias, and edge models
- connected components and segment graph construction
- contour extraction and curve fitting
- primitive and stroke candidate fitting
- layer, group, and scene graph data structures
- render/compare evaluation
- SVG export
- CLI and batch processing
- stable test fixtures and metrics

Python owns:

- SAM/DINO/Grounding-style model integration
- experimental segmentation and grouping models
- embedding extraction
- notebook-driven research
- training scripts for synthetic SVG/raster corpora
- optional proposal services used by the Rust core

The Python layer must not directly own final SVG output. It should emit structured proposals such as masks, labels, embeddings, confidence scores, grouping hints, and primitive/layer hypotheses. The Rust core imports those proposals, scores them, and decides through geometry and renderer verification.

## Data Boundary

The boundary between Rust and Python should use explicit versioned data formats rather than ad hoc in-memory coupling.

Initial exchange types:

- `SegmentGraph`
- `MaskProposal`
- `FeatureEmbedding`
- `GroupProposal`
- `ShapeCandidate`
- `LayerHypothesis`
- `EvaluationReport`

Likely encodings:

- JSON for small metadata and debugging.
- PNG or compressed binary masks for masks.
- NPZ, Arrow, or another compact array format for embeddings and large numeric arrays.

The exact encoding can evolve, but the core rule is that every AI proposal must be inspectable, reproducible, and optional.

## Consequences

The engine can ship and run without AI for baseline vector-like inputs.

AI integration remains replaceable. A SAM-based provider, a DINO-based provider, a cloud model, or a future Morphea-specific model can all target the same proposal interface.

The Rust core stays suitable for CLI, local desktop, server-side batch jobs, and future WebAssembly deployment.

The project must maintain interface tests for proposal import/export because most integration risk will live at the Rust/Python boundary.

ADR 0028 fixes the initial transport as file/subprocess exchange so the Rust core remains deterministic, optional-AI, and compatible with a future WASM path.

The boundary should be revalidated during M6. If AI providers become latency-critical or require interactive serving, the project can add a service transport without changing ownership of final reconstruction.

Some duplication is acceptable: Python may have research-only prototypes of operations that later move into Rust when they become production-critical.

## Alternatives Considered

- Python-first implementation: rejected for the long-term core because packaging, performance, determinism, and browser/server deployment would become harder.
- Rust-only implementation: rejected because current AI segmentation and vision-model ecosystems move much faster in Python.
- C++ core with Python bindings: viable, but rejected for now because Rust gives better memory safety and a cleaner path to WASM and modern CLI/library packaging.
- TypeScript/Web-first implementation: rejected for the core because heavy image processing, graph optimization, and geometry fitting are better handled outside JavaScript. TypeScript remains appropriate for inspection and editing UI.
