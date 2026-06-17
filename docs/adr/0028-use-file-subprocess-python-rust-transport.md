# ADR 0028: Use File/Subprocess Python-Rust Proposal Transport

Status: Accepted
Date: 2026-06-18

## Context

ADR 0006 chooses a Rust deterministic core with a Python AI/research layer. It leaves the transport open. Options include in-process bindings, a long-running local service, direct IPC, or file/subprocess exchange.

Morphea also wants the Rust core to remain usable without AI and potentially suitable for WASM.

## Decision Drivers

- AI must stay optional.
- Rust core should remain deterministic and packageable.
- WASM compatibility conflicts with mandatory in-process Python.
- Proposal artifacts should be inspectable and reproducible.

## Decision

Use a file/subprocess boundary for initial Python-to-Rust proposal exchange.

Python proposal providers should write versioned metadata and artifacts:

- JSON for proposals and metadata
- PNG or binary masks for masks
- NPZ/Arrow-like blobs for embeddings when needed
- manifest files tying artifacts together

Rust imports these artifacts as optional hypotheses. In-process Python bindings are rejected for the core path because they make packaging, determinism, and WASM harder.

## Consequences

The Python layer can evolve independently from the Rust core.

Artifacts can be inspected, replayed, and used in regression tests.

The transport can later be wrapped by a local service or API without changing the core data contract.

## Alternatives Considered

- PyO3/in-process Python.
  Reason not chosen: tight coupling and poor WASM compatibility.
- Long-running local service as the first transport.
  Reason not chosen: useful later, but more operational complexity than files/subprocess for early research.
- JSON-only transport.
  Reason not chosen: masks and embeddings can become too large for JSON alone.
