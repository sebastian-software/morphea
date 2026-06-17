# Competitor Profile: Recraft

Date: 2026-06-17
URL: https://www.recraft.ai/

## Summary

Recraft is the most technically relevant AI design-platform competitor found in this pass. It positions itself around production-grade raster and vector generation, model variants with vector capabilities, API access, style consistency, brand colors, and raster image vectorization.

Compared with Canva and Kittl, Recraft appears closer to a model/API competitor for AI-native vector workflows.

## Core Implementation Idea

AI-native image and vector generation plus conversion:

```text
prompt / image / style input
  -> model-driven raster or vector output
  -> vectorization or format conversion
  -> palette/style/brand controls
  -> API or Studio workflow
```

Recraft separates AI vector generation, image vectorization, style control, and API usage in its public docs.

## Product and Technical Claims

As of the 2026-06-17 research pass, public Recraft pages and docs claim the following. Treat model, user, and generated-image figures as public/self-reported claims unless separately validated.

Public claims include:

- production-grade image and vector generation
- model families such as V4 and V4.1 with vector variants
- text-to-SVG and editable vector graphics positioning
- typography and text handling claims
- style consistency controls
- brand colors
- raster image vectorizer for JPG, PNG, and WebP to SVG
- API vectorization and image generation
- OpenAI-compatible API usage
- background removal
- inpainting and outpainting
- upscaling
- remixing
- style creation

Recraft Studio vectorization docs expose concrete user controls:

- `Color Reduction` slider
- swatches and spectrum recoloring
- caveats for photorealistic, 3D, or textured inputs

Those controls are directly relevant to Morphea's palette/material handling.

## Company and News Context

Public company/news context claimed in public pages and press material includes:

- founded in 2022
- headquartered in London
- 3M+ users
- 350M+ images generated
- official press releases for $12M Series A and $30M Series B
- public coverage of founder Anna Veronika Dorogush
- public claims around Chat Mode, NVIDIA Blackwell work, and V4.1 model releases

Confidence: High for official pages and press releases, medium for third-party founder coverage.

## Terms and Training Constraints

Recraft's API terms state that API assets may not be used to train AI models and that Recraft will not train on API assets except for limited support/legal/policy uses. Privacy terms say AI input/output is not used by third-party providers for training unless authorized, while Recraft may train proprietary models unless opted out.

Practical Morphea rule:

- Do not use Recraft API outputs for model training.
- Treat Recraft service outputs as legally constrained competitive artifacts.
- Use public docs for product analysis.
- Build Morphea's training/evaluation data from owned, licensed, or synthetic SVG/raster pairs.

## Strengths to Learn From

- Strong separation of API, Studio, model families, and vectorization docs.
- Explicit vector model positioning.
- Color reduction and recoloring controls.
- Style and brand controls.
- API-first path for automation.
- Clear caveats around difficult input types.

## Gaps and Opportunities for Morphea

- Recraft may be stronger at generation and creative transformation than faithful reconstruction of existing raster logos.
- Exact SVG structure quality, primitive preservation, and layer semantics need direct testing.
- The system is proprietary and model-centric.
- Terms constrain using outputs for training.

## Morphea Takeaways

Recraft's most important lesson is product architecture: separate generation, vectorization, style control, and API surfaces, but let them share the same design vocabulary.

For Morphea, comparable controls should include:

- color reduction and palette locks
- brand color snapping
- texture/photo caveats
- API-visible metrics
- deterministic output profiles
- explicit distinction between faithful reconstruction and AI regeneration

## Benchmark Role

High-priority adjacent AI vector/model/API benchmark, with legal caution.

## Sources

- Homepage: https://www.recraft.ai/
- AI Vector Generator: https://www.recraft.ai/ai-vector-generator
- Image Vectorizer: https://www.recraft.ai/ai-image-vectorizer
- API page: https://www.recraft.ai/api
- Docs index: https://www.recraft.ai/docs/llms.txt
- API getting started: https://www.recraft.ai/docs/api-reference/getting-started.md
- Studio vectorizing docs: https://www.recraft.ai/docs/recraft-studio/format-conversions-and-scaling/vectorizing.md
- About: https://www.recraft.ai/about
- Press releases: https://www.recraft.ai/press-releases
- TechCrunch founder/Series A coverage: https://techcrunch.com/2024/01/17/can-recrafts-foundational-model-for-graphic-design-swerve-the-ai-controversy/
- Terms: https://www.recraft.ai/legal/terms
- Privacy: https://www.recraft.ai/legal/privacy
- Main landscape: ../competitors.md
