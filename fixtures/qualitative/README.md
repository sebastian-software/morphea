# Qualitative Review Fixtures

Date: 2026-06-19
Status: Active manifest, awaiting curated samples

This directory is reserved for real-world qualitative review samples. These
samples are a release-confidence gate, not synthetic Golden fixtures, and they
must not be added until source and license or internal permission notes are
clear.

The manifest at `manifest.json` is validated by:

```text
cargo run -- fixtures qualitative-check
```

Approved samples must include source, license, permission, and artifact
metadata. The check can pass for an empty manifest, but its report keeps
`ready_for_release_gate` false until at least one approved sample with existing
artifacts is curated.
