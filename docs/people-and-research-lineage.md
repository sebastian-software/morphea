# People and Research Lineage

Date: 2026-06-17

This document tracks public people, academic, research, and founder lineage behind relevant commercial vectorization and AI design products. It is intentionally evidence-oriented: public claims are useful, but they are not treated as proof of internal implementation unless the source directly supports that conclusion.

## Research Rules

- Use public sources only.
- Prefer official company pages, papers, conference pages, repositories, and public press material.
- Do not rely on gated LinkedIn-only content as a primary source.
- Separate confirmed public facts from inference.
- Record negative findings when no public research trail is found.
- Treat competitor outputs and service behavior as legally constrained unless terms and permissions are clear.

## Cedar Lake Ventures, Vector Magic, and Vectorizer.AI

### Public People and Company Lineage

Cedar Lake Ventures is the strongest competitor lineage found so far.

Publicly named people:

- James Diebel
- Jacob Norda
- Dani Schaub

Publicly named early investors and supporters:

- Charles River Ventures
- Steve Blank
- Sebastian Thrun
- Magnus Sandberg

Vector Magic's about page states that the company was founded in December 2007 by James Diebel and Jacob Norda. It also states that the technology behind Vector Magic was developed as part of a Stanford University Artificial Intelligence research project. The same page says James Diebel holds Stanford MS and PhD degrees in Aeronautics and Astronautics and started the research project that led to Vector Magic while he was a Stanford graduate student. Jacob Norda is described as having a Master's in Electrical Engineering and Applied Physics from Linkoping Institute of Technology, including one scholarship year at Stanford, then engineering and management work before joining the project.

Cedar Lake's company page lists both Vector Magic and Vectorizer.AI as Cedar Lake Ventures properties. Vectorizer.AI is positioned as a deep-learning based raster-to-vector product, while Vector Magic is the earlier mature bitmap-to-vector product.

### Research Documents Found

Found:

- Official claim of Stanford AI research origin for Vector Magic.
- Official founder biographies with Stanford-related background.
- Official continuity from Vector Magic, Inc. to Cedar Lake Ventures, Inc.
- Official Cedar Lake product portfolio tying Vector Magic and Vectorizer.AI to the same operator.

Not found in this pass:

- A public paper that explicitly describes the Vector Magic or Vectorizer.AI vectorization algorithm.
- A public Stanford thesis or technical report clearly identifiable as the algorithmic basis of Vector Magic.
- A public talk or patent that cleanly maps the current Vectorizer.AI pipeline to named authors.

### Relevance to Morphea

This lineage matters because it suggests that the strongest commercial vectorization competitor did not emerge as a simple path-tracing utility. The public story points to an AI research origin, then a long productization path, then a newer product with explicit deep-learning and computational-geometry claims.

Morphea should learn from this at the architecture level:

- A credible high-quality vectorizer likely needs a rich internal representation, not just contours.
- Product maturity matters: palette controls, export compatibility, CLI/API, retained jobs, and predictable output modes are competitive features.
- The absence of public algorithm papers means Morphea should not expect to clone the exact Cedar Lake method. It should instead build an open, inspectable alternative around segment graphs, layer hypotheses, primitive fitting, and renderer verification.

### Open Research Questions

- Search Stanford thesis catalogs and archived project pages for James Diebel plus vectorization, tracing, image segmentation, and graphics reconstruction.
- Search patent databases for Cedar Lake Ventures, Vector Magic, James Diebel, Jacob Norda, and related vectorization terms.
- Investigate whether any older Stanford AI course/project pages mention the original tracer.
- Keep legal constraints visible: use public product claims for analysis, not service outputs for training or unauthorized benchmarking.

## Recraft

### Public People and Company Lineage

Recraft is the strongest AI-design-platform lineage found so far.

Publicly relevant person:

- Anna Veronika Dorogush, founder and CEO of Recraft.

Public company material says Recraft was founded in 2022, is headquartered in London, and focuses on AI image generation and editing for professional designers, including vector art, illustrations, icons, and brand-consistent design. Recraft's public pages and press releases emphasize proprietary model development, API access, vector generation, raster image vectorization, brand/style control, and fast iteration inside a design workflow.

Third-party coverage links Dorogush to a strong machine-learning systems background before Recraft, including leadership of ML systems at Yandex and creation of CatBoost.

### Research Documents Found

Found:

- CatBoost: unbiased boosting with categorical features.
- CatBoost: gradient boosting with categorical features support.
- Public Recraft pages describing model families, vector generation, image vectorization, API access, and design-specific capabilities.
- Public press releases about Series A and Series B financing, model releases, and product positioning.

Not found in this pass:

- A Recraft paper that discloses its current vector-generation or raster-to-vectorization model architecture.
- A public technical talk describing Recraft's vector-specific model internals in enough detail to implement from it.

### Relevance to Morphea

The CatBoost papers are not vectorization papers. Their value is lineage: Recraft's founder has a real ML systems and applied research background. That makes Recraft strategically important as an AI-native design competitor, but it does not directly reveal an SVG reconstruction pipeline.

Morphea takeaways:

- Separate model capability from product workflow. Recraft is strong because it packages model output, style control, brand colors, editing, and API workflows together.
- Treat vector generation and raster vectorization as related but different products.
- Study Recraft for product surface and design workflow, not as a transparent algorithm reference.

### Open Research Questions

- Track whether Recraft publishes a model card, paper, or technical blog for its vector models.
- Search public conference talks by Anna Dorogush for design-model architecture details.
- Track API documentation changes for vector-specific controls and output metadata.

## Kittl

### Public People and Company Lineage

Public Kittl materials point more toward design, typography, and creator workflow than academic image-vectorization research.

Publicly relevant people from prior research:

- Tobias Saul
- Nicolas Heymann

The strongest public lineage is Kittl's roots in Heritage Type and a design/type workflow orientation. Kittl's competitive relevance is therefore product and UX rather than a known research algorithm.

### Research Documents Found

Found:

- Public product pages for AI vector generation, vectorization, and vector editing.
- Public company/history material connecting Kittl to Heritage Type and the 2022 rebrand.

Not found in this pass:

- Public academic papers by the founders related to segmentation, vectorization, SVG reconstruction, or computer vision.
- A disclosed vectorization algorithm.

### Relevance to Morphea

Kittl is still useful as a workflow competitor. Its relevance is how non-technical users expect vector generation, vector editing, templates, typography, and exports to fit together.

## VectorEZ and Asteride Software

### Public People and Company Lineage

VectorEZ appears to be a small desktop vectorization product by Asteride Software SAS in France.

Public company registry information from prior research identified:

- Asteride Software SAS
- SIREN 942036674
- Creation date 2025-03-13

The French registry also exposes officer data, but the named individual is not analytically important for Morphea's technical planning and is intentionally not repeated here. Keep small-company personal details out of this document unless they connect to a public technical paper, talk, patent, repository, or product claim relevant to vectorization.

### Research Documents Found

Found:

- Product documentation describing a transparent single-color pipeline: edge detection, closed-contour detection, contour discretization, and Bezier fitting.
- Public product pages, help, FAQ, pricing, and news.
- Public company registry entry.

Not found in this pass:

- Academic papers or talks connected to VectorEZ.
- Open-source code.
- A disclosed multi-color, AI, or layer-inference pipeline.

### Relevance to Morphea

VectorEZ is valuable because it is explicit about a narrow implementation idea. It is not trying to solve the same full-color layer reconstruction problem. Its value is as a focused baseline for simple silhouette and contour workflows.

## Adobe, Corel, and Canva

### Public Lineage Status

For Adobe Illustrator Image Trace, CorelDRAW PowerTRACE, and Canva's SVG/vector tools, this pass did not find a clean person-level academic lineage comparable to Vector Magic's Stanford claim or Recraft's founder ML research trail.

The public evidence is mostly product-level:

- Adobe exposes mature Image Trace controls and generative-vector workflows inside Illustrator and Express.
- CorelDRAW PowerTRACE exposes a strong production distinction between centerline tracing and outline tracing.
- Canva exposes broad design-platform conversion, SVG editing, and AI generation workflows.

### Relevance to Morphea

These products are still major baselines, but their research trail should be treated as corporate/product lineage unless patents, Adobe Research publications, or named technical talks are found.

Open research questions:

- Search Adobe Research and patent databases for Image Trace, Live Trace, vectorization, image tracing, gradient tracing, and vector primitive recognition.
- Search Corel historical manuals, patents, and developer material for PowerTRACE.
- Search Canva engineering and Leonardo.ai acquisition material for vector-generation or segmentation-specific details.

## Cross-Product Takeaways

1. Cedar Lake has the strongest public vectorization-specific academic origin story, but the algorithm itself remains unpublished in this pass.
2. Recraft has the strongest visible AI/ML research lineage through its founder, but not a public vectorization method paper.
3. Kittl appears strongest as a design/type workflow competitor, not an algorithmic research source.
4. VectorEZ is technically narrow but unusually transparent about its classic contour pipeline.
5. Adobe, Corel, and Canva remain important baselines even without public person-level research trails.

## Research Queue

- Search Stanford thesis/project archives for Vector Magic origins.
- Search patent databases for commercial tracing and vectorization systems.
- Track Recraft technical publications and talks.
- Add a patent-research document if enough relevant filings appear.
- Keep this document updated whenever a founder, paper, talk, repository, or patent is found.

## Sources

- Vector Magic About: https://vectormagic.com/about
- Cedar Lake Ventures: https://cedarlakeventures.com/
- Vectorizer.AI: https://vectorizer.ai/
- Recraft About: https://www.recraft.ai/about
- Recraft Press Releases: https://www.recraft.ai/press-releases
- Recraft AI Image Vectorizer: https://www.recraft.ai/ai-image-vectorizer
- Recraft Studio Vectorizing Docs: https://www.recraft.ai/docs/recraft-studio/format-conversions-and-scaling/vectorizing.md
- TechCrunch Recraft Series A / founder coverage: https://techcrunch.com/2024/01/17/can-recrafts-foundational-model-for-graphic-design-swerve-the-ai-controversy/
- CatBoost: unbiased boosting with categorical features: https://arxiv.org/abs/1706.09516
- CatBoost: gradient boosting with categorical features support: https://arxiv.org/abs/1810.11363
- VectorEZ: https://vectorez.com/
- VectorEZ Help: https://vectorez.com/vectorizer/help
- French company search for Asteride Software: https://recherche-entreprises.api.gouv.fr/search?q=ASTERIDE%20SOFTWARE
