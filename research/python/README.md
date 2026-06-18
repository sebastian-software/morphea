# Python Research Area

Date: 2026-06-18
Status: Active boundary seed

Responsibilities:

- synthetic fixture generation experiments
- mask and proposal-provider prototypes
- model ablations
- notebooks and one-off inspection scripts

Durable artifacts emitted from this area should use the shared JSON schemas consumed by the Rust core.

## Boundary Smoke Provider

`empty_proposal_provider.py` emits a valid but empty `AiProposalBundle`. It is
used through `morphea ai run-provider` to exercise the Python-to-Rust execution
boundary before any model runtime is introduced.

`ablation_proposal_provider.py` emits a valid non-empty bundle with one
deterministic report-only proposal. It defaults to a grouping proposal and can
emit mask, primitive, layer, repair, or material proposal types via
`--proposal-type`, attach PNG mask artifacts via `--mask-artifact`, and attach
JSON dense feature map artifacts via `--feature-artifact`. It gives `morphea
eval --ai-proposals` a concrete ablation input without enabling model execution
or letting Python proposals alter deterministic scores.

Example:

```bash
cargo run -p morphea -- ai run-provider \
  --provider research/python/empty_proposal_provider.py \
  --input-id fixtures/golden/mark-same-color-repeat-blocks/input-512.png \
  --input fixtures/golden/mark-same-color-repeat-blocks/input-512.png \
  --output /tmp/morphea-empty-ai-proposals.json

cargo run -p morphea -- ai run-provider \
  --provider research/python/ablation_proposal_provider.py \
  --input-id fixtures/golden/mark-same-color-repeat-blocks/input-512.png \
  --input fixtures/golden/mark-same-color-repeat-blocks/input-512.png \
  --output /tmp/morphea-ablation-ai-proposals.json \
  --provider-arg=--proposal-type \
  --provider-arg grouping \
  --provider-arg=--mask-artifact \
  --provider-arg fixtures/golden/mark-same-color-repeat-blocks/masks/visible_shape_000.png \
  --provider-arg=--feature-artifact \
  --provider-arg target/ai/example-dense-feature-map.json

cargo run -p morphea -- eval fixtures/golden/mark-same-color-repeat-blocks \
  --ai-proposals /tmp/morphea-ablation-ai-proposals.json \
  --output /tmp/morphea-ai-ablation-report.json
```
