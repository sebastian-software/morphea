use crate::fixtures::GroundTruth;
use crate::schema::{
    ArtifactKind, ArtifactRef, BoundingBox, CorrectionOperation, CorrectionOperationType,
    CorrectionTarget, CorrectionTargetKind, Metadata, SCHEMA_VERSION, default_schema_version,
    validate_schema_version,
};
use image::{ImageBuffer, Rgba, imageops::FilterType};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::Path,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RasterError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("image error: {0}")]
    Image(String),
    #[error("schema error: {0}")]
    Schema(#[from] crate::schema::SchemaError),
    #[error("could not create image buffer {width}x{height}")]
    ImageBufferAllocation { width: u32, height: u32 },
    #[error("ground-truth mask is missing from segment output: {0}")]
    MissingMask(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerMaskBundle {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub input_id: String,
    pub image: ImageEvidence,
    pub palette: Vec<PaletteEntry>,
    pub segments: Vec<SegmentMask>,
    #[serde(default)]
    pub material_regions: Vec<MaterialRegion>,
    pub overlays: Vec<ArtifactRef>,
    pub correction_operations: Vec<crate::schema::CorrectionOperation>,
    #[serde(default)]
    pub metadata: Metadata,
}

impl LayerMaskBundle {
    pub fn validate(&self) -> Result<(), RasterError> {
        validate_schema_version(&self.schema_version)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageEvidence {
    pub width: u32,
    pub height: u32,
    pub visible_pixels: u64,
    pub transparent_pixels: u64,
    pub uncertain_pixels: u64,
    pub artifact_risk_pixels: u64,
    pub antialias: AntialiasEvidence,
    pub palette_assignment: PaletteAssignmentEvidence,
    pub effective_resolution: EffectiveResolution,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntialiasEvidence {
    pub opaque_visible_pixels: u64,
    pub partial_alpha_pixels: u64,
    pub partial_alpha_ratio: f64,
    pub artifact_risk_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteAssignmentEvidence {
    pub assigned_visible_pixels: u64,
    pub unassigned_visible_pixels: u64,
    pub assigned_visible_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveResolution {
    pub width: u32,
    pub height: u32,
    pub reliable_feature_px: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteEntry {
    pub color: String,
    pub rgba: [u8; 4],
    pub pixel_count: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentMask {
    pub segment_id: String,
    pub palette_index: usize,
    pub color: String,
    pub pixel_count: u64,
    pub connected_components: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_iou: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<ArtifactRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialRegion {
    pub region_id: String,
    pub kind: String,
    pub strategy: String,
    pub bbox: BoundingBox,
    pub pixel_count: u64,
    pub confidence: f64,
    #[serde(default)]
    pub source_segment_ids: Vec<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerMaskOptions {
    pub max_palette_entries: usize,
    pub color_tolerance: u8,
    pub background: Option<[u8; 3]>,
    pub emit_masks: bool,
    pub emit_overlay: bool,
}

impl Default for LayerMaskOptions {
    fn default() -> Self {
        Self {
            max_palette_entries: 16,
            color_tolerance: 8,
            background: None,
            emit_masks: true,
            emit_overlay: true,
        }
    }
}

pub fn analyze_raster_to_layer_mask_bundle(
    input_id: impl Into<String>,
    input_path: impl AsRef<Path>,
    output_dir: Option<&Path>,
    options: LayerMaskOptions,
) -> Result<LayerMaskBundle, RasterError> {
    let image = image::open(input_path.as_ref())
        .map_err(|err| RasterError::Image(err.to_string()))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let raw = image.as_raw();
    let ignored_background_pixels =
        count_ignored_background_pixels(raw, options.background, options.color_tolerance);
    let effective_raw = raster_evidence_input(raw, options.background, options.color_tolerance);
    let raw = effective_raw.as_slice();

    let mut transparent_pixels = 0_u64;
    let mut uncertain_pixels = 0_u64;
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for pixel in raw.chunks_exact(4) {
        let rgba = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if rgba[3] == 0 {
            transparent_pixels += 1;
            continue;
        }
        if rgba[3] < 255 {
            uncertain_pixels += 1;
        }
        *counts.entry(rgba).or_default() += 1;
    }

    let mut palette: Vec<PaletteEntry> = counts
        .into_iter()
        .map(|(rgba, pixel_count)| PaletteEntry {
            color: rgba_to_hex(rgba),
            rgba,
            pixel_count,
        })
        .collect();
    palette.sort_by(|a, b| {
        b.pixel_count
            .cmp(&a.pixel_count)
            .then_with(|| a.color.cmp(&b.color))
    });
    palette.truncate(options.max_palette_entries);

    let segment_seeds = segment_palette_seeds(&palette, options.max_palette_entries);
    let palette_assignment =
        palette_assignment_evidence(raw, &segment_seeds, options.color_tolerance);
    let artifact_risk_pixels =
        count_artifact_risk_pixels(raw, &segment_seeds, options.color_tolerance);
    let visible_pixels = u64::from(width) * u64::from(height) - transparent_pixels;
    let opaque_visible_pixels = visible_pixels.saturating_sub(uncertain_pixels);
    let partial_alpha_ratio = ratio(uncertain_pixels, visible_pixels);
    let artifact_risk_ratio = ratio(artifact_risk_pixels, visible_pixels);
    let material_regions = detect_deferred_material_regions(raw, width, height, visible_pixels);
    let correction_operations = correction_operations_for_evidence(
        uncertain_pixels,
        artifact_risk_pixels,
        partial_alpha_ratio,
        artifact_risk_ratio,
        &material_regions,
    );
    let mut segments = Vec::with_capacity(segment_seeds.len());
    let mut overlays = vec![];
    let output_dir = output_dir.map(Path::to_path_buf);
    if let Some(output_dir) = &output_dir {
        fs::create_dir_all(output_dir)?;
    }

    for (index, entry) in segment_seeds.iter().enumerate() {
        let mask = build_color_family_mask(raw, entry.rgba, options.color_tolerance);
        let pixel_count = mask.iter().filter(|value| **value != 0).count() as u64;
        let connected_components = count_connected_components(&mask, width, height);
        let segment_id = format!("segment_{index:03}");
        let mask_ref = if options.emit_masks {
            if let Some(output_dir) = &output_dir {
                let mask_path = output_dir.join(format!("{segment_id}.png"));
                write_mask_png(&mask_path, &mask, width, height)?;
                Some(ArtifactRef {
                    kind: ArtifactKind::LayerMaskBundle,
                    path: mask_path.display().to_string(),
                    width: Some(width),
                    height: Some(height),
                    sha256: None,
                })
            } else {
                None
            }
        } else {
            None
        };

        segments.push(SegmentMask {
            segment_id,
            palette_index: index,
            color: entry.color.clone(),
            pixel_count,
            connected_components,
            visible_iou: None,
            mask: mask_ref,
        });
    }

    if options.emit_overlay {
        if let Some(output_dir) = &output_dir {
            let overlay_path = output_dir.join("segments-overlay.png");
            write_overlay_png(&overlay_path, raw, width, height, &palette)?;
            overlays.push(ArtifactRef {
                kind: ArtifactKind::LayerMaskBundle,
                path: overlay_path.display().to_string(),
                width: Some(width),
                height: Some(height),
                sha256: None,
            });

            let palette_assignment_path = output_dir.join("palette-assignment.png");
            write_palette_assignment_png(
                &palette_assignment_path,
                raw,
                width,
                height,
                &segment_seeds,
                options.color_tolerance,
            )?;
            overlays.push(ArtifactRef {
                kind: ArtifactKind::LayerMaskBundle,
                path: palette_assignment_path.display().to_string(),
                width: Some(width),
                height: Some(height),
                sha256: None,
            });

            let ignored_background_path = output_dir.join("ignored-background.png");
            write_ignored_background_png(
                &ignored_background_path,
                image.as_raw(),
                width,
                height,
                options.background,
                options.color_tolerance,
            )?;
            overlays.push(ArtifactRef {
                kind: ArtifactKind::LayerMaskBundle,
                path: ignored_background_path.display().to_string(),
                width: Some(width),
                height: Some(height),
                sha256: None,
            });

            let uncertainty_path = output_dir.join("uncertainty.png");
            write_alpha_class_png(&uncertainty_path, raw, width, height, AlphaClass::Partial)?;
            overlays.push(ArtifactRef {
                kind: ArtifactKind::LayerMaskBundle,
                path: uncertainty_path.display().to_string(),
                width: Some(width),
                height: Some(height),
                sha256: None,
            });

            let artifact_risk_path = output_dir.join("artifact-risk.png");
            write_artifact_risk_png(
                &artifact_risk_path,
                raw,
                width,
                height,
                &segment_seeds,
                options.color_tolerance,
            )?;
            overlays.push(ArtifactRef {
                kind: ArtifactKind::LayerMaskBundle,
                path: artifact_risk_path.display().to_string(),
                width: Some(width),
                height: Some(height),
                sha256: None,
            });

            if !material_regions.is_empty() {
                let material_path = output_dir.join("deferred-material.png");
                write_deferred_material_png(&material_path, raw, width, height)?;
                overlays.push(ArtifactRef {
                    kind: ArtifactKind::LayerMaskBundle,
                    path: material_path.display().to_string(),
                    width: Some(width),
                    height: Some(height),
                    sha256: None,
                });
            }
        }
    }

    Ok(LayerMaskBundle {
        schema_version: SCHEMA_VERSION.to_owned(),
        input_id: input_id.into(),
        image: ImageEvidence {
            width,
            height,
            visible_pixels,
            transparent_pixels,
            uncertain_pixels,
            artifact_risk_pixels,
            antialias: AntialiasEvidence {
                opaque_visible_pixels,
                partial_alpha_pixels: uncertain_pixels,
                partial_alpha_ratio,
                artifact_risk_ratio,
            },
            palette_assignment,
            effective_resolution: EffectiveResolution {
                width,
                height,
                reliable_feature_px: 2,
            },
        },
        palette,
        segments,
        material_regions,
        overlays,
        correction_operations,
        metadata: background_metadata(options.background, ignored_background_pixels),
    })
}

fn raster_evidence_input(raw: &[u8], background: Option<[u8; 3]>, tolerance: u8) -> Vec<u8> {
    let mut effective = raw.to_vec();
    if let Some(background) = background {
        for pixel in effective.chunks_exact_mut(4) {
            if pixel[3] != 0 && rgb_matches_background(pixel, background, tolerance) {
                pixel[3] = 0;
            }
        }
        recover_background_composited_alpha(&mut effective, background, tolerance);
    }
    effective
}

fn recover_background_composited_alpha(raw: &mut [u8], background: [u8; 3], tolerance: u8) {
    let Some(foreground) = dominant_visible_rgba(raw) else {
        return;
    };
    for pixel in raw.chunks_exact_mut(4) {
        if pixel[3] == 0 {
            continue;
        }
        if rgb_within_tolerance(pixel, foreground, tolerance) {
            pixel[0] = foreground[0];
            pixel[1] = foreground[1];
            pixel[2] = foreground[2];
            pixel[3] = 255;
            continue;
        }
        let Some(alpha) = estimate_background_composite_alpha(pixel, foreground, background) else {
            continue;
        };
        pixel[0] = foreground[0];
        pixel[1] = foreground[1];
        pixel[2] = foreground[2];
        pixel[3] = alpha;
    }
}

fn dominant_visible_rgba(raw: &[u8]) -> Option<[u8; 4]> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        *counts
            .entry([pixel[0], pixel[1], pixel[2], pixel[3]])
            .or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|(left_color, left_count), (right_color, right_count)| {
            left_count
                .cmp(right_count)
                .then_with(|| right_color.cmp(left_color))
        })
        .map(|(color, _)| color)
}

fn estimate_background_composite_alpha(
    pixel: &[u8],
    foreground: [u8; 4],
    background: [u8; 3],
) -> Option<u8> {
    let mut alphas = vec![];
    for channel in 0..3 {
        let foreground_delta = f64::from(foreground[channel]) - f64::from(background[channel]);
        if foreground_delta.abs() < 16.0 {
            if pixel[channel].abs_diff(background[channel]) > 16
                && pixel[channel].abs_diff(foreground[channel]) > 16
            {
                return None;
            }
            continue;
        }
        let composite_delta = f64::from(pixel[channel]) - f64::from(background[channel]);
        let alpha = composite_delta / foreground_delta;
        if !(-0.02..=1.02).contains(&alpha) {
            return None;
        }
        alphas.push(alpha.clamp(0.0, 1.0));
    }
    if alphas.is_empty() {
        return None;
    }

    let mean = alphas.iter().sum::<f64>() / alphas.len() as f64;
    if alphas.iter().any(|alpha| (alpha - mean).abs() > 0.08) {
        return None;
    }
    Some((mean * 255.0).round().clamp(1.0, 255.0) as u8)
}

fn count_ignored_background_pixels(raw: &[u8], background: Option<[u8; 3]>, tolerance: u8) -> u64 {
    let Some(background) = background else {
        return 0;
    };
    raw.chunks_exact(4)
        .filter(|pixel| pixel[3] != 0 && rgb_matches_background(pixel, background, tolerance))
        .count() as u64
}

fn background_metadata(background: Option<[u8; 3]>, ignored_background_pixels: u64) -> Metadata {
    let mut metadata = Metadata::new();
    if let Some(background) = background {
        metadata.insert(
            "ignored_background".to_owned(),
            serde_json::json!(rgb_to_hex(background)),
        );
        metadata.insert(
            "ignored_background_pixels".to_owned(),
            serde_json::json!(ignored_background_pixels),
        );
    }
    metadata
}

fn ratio(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn correction_operations_for_evidence(
    uncertain_pixels: u64,
    artifact_risk_pixels: u64,
    partial_alpha_ratio: f64,
    artifact_risk_ratio: f64,
    material_regions: &[MaterialRegion],
) -> Vec<CorrectionOperation> {
    let mut operations = vec![];

    if uncertain_pixels != 0 || artifact_risk_pixels != 0 {
        let mut metadata = Metadata::new();
        metadata.insert(
            "partial_alpha_pixels".to_owned(),
            serde_json::json!(uncertain_pixels),
        );
        metadata.insert(
            "artifact_risk_pixels".to_owned(),
            serde_json::json!(artifact_risk_pixels),
        );
        metadata.insert(
            "partial_alpha_ratio".to_owned(),
            serde_json::json!(partial_alpha_ratio),
        );
        metadata.insert(
            "artifact_risk_ratio".to_owned(),
            serde_json::json!(artifact_risk_ratio),
        );

        operations.push(CorrectionOperation {
            schema_version: default_schema_version(),
            operation_id: "op_annotate_uncertainty_000".to_owned(),
            operation_type: CorrectionOperationType::AnnotateUncertainty,
            inputs: vec![],
            outputs: vec![CorrectionTarget {
                target_id: "region_artifact_risk".to_owned(),
                kind: CorrectionTargetKind::Region,
            }],
            rationale: Some(
                "Partial-alpha or palette-unassigned pixels need review before treating boundary evidence as real geometry."
                    .to_owned(),
            ),
            metadata,
        });
    }

    for (index, region) in material_regions.iter().enumerate() {
        let mut metadata = Metadata::new();
        metadata.insert("material_kind".to_owned(), serde_json::json!(region.kind));
        metadata.insert("strategy".to_owned(), serde_json::json!(region.strategy));
        metadata.insert(
            "confidence".to_owned(),
            serde_json::json!(region.confidence),
        );
        metadata.insert(
            "pixel_count".to_owned(),
            serde_json::json!(region.pixel_count),
        );
        metadata.insert(
            "bbox".to_owned(),
            serde_json::json!({
                "x": region.bbox.x,
                "y": region.bbox.y,
                "width": region.bbox.width,
                "height": region.bbox.height,
            }),
        );
        operations.push(CorrectionOperation {
            schema_version: default_schema_version(),
            operation_id: format!("op_defer_material_{index:03}"),
            operation_type: CorrectionOperationType::AnnotateUncertainty,
            inputs: vec![],
            outputs: vec![CorrectionTarget {
                target_id: region.region_id.clone(),
                kind: CorrectionTargetKind::Region,
            }],
            rationale: Some(
                "Smooth multi-color material should be deferred instead of traced into path bands."
                    .to_owned(),
            ),
            metadata,
        });
    }

    operations
}

pub fn write_layer_mask_bundle(
    path: impl AsRef<Path>,
    bundle: &LayerMaskBundle,
) -> Result<(), RasterError> {
    let encoded =
        serde_json::to_string_pretty(bundle).map_err(|err| RasterError::Image(err.to_string()))?;
    fs::write(path, encoded)?;
    Ok(())
}

pub fn attach_visible_iou_from_ground_truth(
    bundle: &mut LayerMaskBundle,
    ground_truth: &GroundTruth,
    ground_truth_root: impl AsRef<Path>,
) -> Result<(), RasterError> {
    let ground_truth_root = ground_truth_root.as_ref();
    let masks: Vec<Vec<u8>> = ground_truth
        .shapes
        .iter()
        .filter_map(|shape| shape.visible_mask.as_ref())
        .map(|mask_path| {
            read_mask_luma_at_size(
                ground_truth_root.join(mask_path),
                bundle.image.width,
                bundle.image.height,
            )
        })
        .collect::<Result<_, _>>()?;

    if masks.is_empty() {
        return Ok(());
    }
    let union_mask = union_masks(&masks);

    for segment in &mut bundle.segments {
        let mask_ref = segment
            .mask
            .as_ref()
            .ok_or_else(|| RasterError::MissingMask(segment.segment_id.clone()))?;
        let segment_mask =
            read_mask_luma_at_size(&mask_ref.path, bundle.image.width, bundle.image.height)?;
        let best_iou = masks
            .iter()
            .map(|ground_truth_mask| mask_iou(&segment_mask, ground_truth_mask))
            .chain(std::iter::once(mask_iou(&segment_mask, &union_mask)))
            .fold(0.0, f64::max);
        segment.visible_iou = Some(best_iou);
    }

    Ok(())
}

fn union_masks(masks: &[Vec<u8>]) -> Vec<u8> {
    let Some(first) = masks.first() else {
        return vec![];
    };
    let mut union = vec![0; first.len()];
    for mask in masks {
        debug_assert_eq!(mask.len(), union.len());
        for (index, value) in mask.iter().enumerate() {
            if *value != 0 {
                union[index] = 255;
            }
        }
    }
    union
}

fn rgba_to_hex(rgba: [u8; 4]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        rgba[0], rgba[1], rgba[2], rgba[3]
    )
}

fn read_mask_luma_at_size(
    path: impl AsRef<Path>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RasterError> {
    let image = image::open(path.as_ref())
        .map_err(|err| RasterError::Image(err.to_string()))?
        .to_rgba8();
    let image = if image.width() == width && image.height() == height {
        image
    } else {
        image::imageops::resize(&image, width, height, FilterType::Nearest)
    };
    Ok(image
        .as_raw()
        .chunks_exact(4)
        .map(|pixel| if pixel[0] > 0 { 255 } else { 0 })
        .collect())
}

fn mask_iou(a: &[u8], b: &[u8]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    let mut intersection = 0_u64;
    let mut union = 0_u64;

    for (a, b) in a.iter().zip(b.iter()) {
        let a_on = *a != 0;
        let b_on = *b != 0;
        if a_on && b_on {
            intersection += 1;
        }
        if a_on || b_on {
            union += 1;
        }
    }

    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

pub(crate) fn detect_deferred_material_regions(
    raw: &[u8],
    width: u32,
    height: u32,
    visible_pixels: u64,
) -> Vec<MaterialRegion> {
    if visible_pixels < 1024 {
        return vec![];
    }

    let Some(bbox) = visible_bbox(raw, width, height) else {
        return vec![];
    };
    if let Some(region) = detect_shadow_material_region(raw, width, height, visible_pixels, bbox) {
        return vec![region];
    }
    if let Some(region) =
        detect_transparency_material_region(raw, width, height, visible_pixels, bbox)
    {
        return vec![region];
    }
    if let Some(region) =
        detect_raster_unsuitable_material_region(raw, width, height, visible_pixels, bbox)
    {
        return vec![region];
    }

    let distinct_rgb_count = distinct_visible_rgb_count(raw);
    let dominant_ratio = dominant_visible_rgb_ratio(raw, visible_pixels);
    if distinct_rgb_count < 24 || dominant_ratio > 0.15 {
        return vec![];
    }

    let (mut axis_hint, mut axis_delta) = gradient_axis_hint(raw, width, bbox);
    let radial_delta = radial_gradient_center_edge_delta(raw, width, bbox).unwrap_or(0.0);
    if axis_delta < 48.0 {
        if radial_delta < 48.0 {
            return vec![];
        }
        axis_hint = "radial";
        axis_delta = radial_delta;
    }

    let confidence = ((distinct_rgb_count as f64 / 128.0).min(1.0) * 0.65
        + (1.0 - dominant_ratio).clamp(0.0, 1.0) * 0.35)
        .clamp(0.0, 1.0);
    let mut metadata = Metadata::new();
    metadata.insert(
        "distinct_visible_rgb_count".to_owned(),
        serde_json::json!(distinct_rgb_count),
    );
    metadata.insert(
        "dominant_visible_rgb_ratio".to_owned(),
        serde_json::json!(dominant_ratio),
    );
    metadata.insert("axis_hint".to_owned(), serde_json::json!(axis_hint));
    metadata.insert("axis_color_delta".to_owned(), serde_json::json!(axis_delta));
    if radial_delta > 0.0 {
        metadata.insert(
            "radial_center_edge_delta".to_owned(),
            serde_json::json!(radial_delta),
        );
    }

    vec![MaterialRegion {
        region_id: "material_000".to_owned(),
        kind: "gradient".to_owned(),
        strategy: "defer_material".to_owned(),
        bbox,
        pixel_count: visible_pixels,
        confidence,
        source_segment_ids: vec![],
        metadata,
    }]
}

fn detect_raster_unsuitable_material_region(
    raw: &[u8],
    width: u32,
    height: u32,
    visible_pixels: u64,
    bbox: BoundingBox,
) -> Option<MaterialRegion> {
    let distinct_rgb_count = distinct_visible_rgb_count(raw);
    let dominant_ratio = dominant_visible_rgb_ratio(raw, visible_pixels);
    let max_rgb_range = max_visible_rgb_channel_range(raw);
    let texture = visible_neighbor_texture(raw, width, height, bbox);

    if distinct_rgb_count < 48
        || dominant_ratio > 0.08
        || max_rgb_range < 96
        || texture.mean_delta < 8.0
        || texture.high_contrast_ratio < 0.06
    {
        return None;
    }

    let distinct_score = (distinct_rgb_count as f64 / 512.0).min(1.0);
    let range_score = (max_rgb_range as f64 / 192.0).min(1.0);
    let texture_score = (texture.mean_delta / 32.0).min(1.0);
    let confidence =
        (distinct_score * 0.35 + range_score * 0.25 + texture_score * 0.40).clamp(0.0, 1.0);
    let mut metadata = Metadata::new();
    metadata.insert(
        "distinct_visible_rgb_count".to_owned(),
        serde_json::json!(distinct_rgb_count),
    );
    metadata.insert(
        "dominant_visible_rgb_ratio".to_owned(),
        serde_json::json!(dominant_ratio),
    );
    metadata.insert(
        "max_rgb_channel_range".to_owned(),
        serde_json::json!(max_rgb_range),
    );
    metadata.insert(
        "mean_neighbor_rgb_delta".to_owned(),
        serde_json::json!(texture.mean_delta),
    );
    metadata.insert(
        "high_contrast_neighbor_ratio".to_owned(),
        serde_json::json!(texture.high_contrast_ratio),
    );

    Some(MaterialRegion {
        region_id: "material_000".to_owned(),
        kind: "raster_unsuitable".to_owned(),
        strategy: "raster_fallback".to_owned(),
        bbox,
        pixel_count: visible_pixels,
        confidence,
        source_segment_ids: vec![],
        metadata,
    })
}

fn detect_transparency_material_region(
    raw: &[u8],
    width: u32,
    height: u32,
    visible_pixels: u64,
    fallback_bbox: BoundingBox,
) -> Option<MaterialRegion> {
    let partial_alpha_pixels = count_partial_alpha_pixels(raw);
    let partial_alpha_ratio = ratio(partial_alpha_pixels, visible_pixels);
    if partial_alpha_ratio < 0.65 {
        return None;
    }

    let distinct_partial_alpha_count = distinct_partial_alpha_count(raw);
    let bbox = partial_alpha_bbox(raw, width, height).unwrap_or(fallback_bbox);
    let confidence = (partial_alpha_ratio * 0.75
        + (1.0 - (distinct_partial_alpha_count as f64 / 64.0).min(1.0)) * 0.25)
        .clamp(0.0, 1.0);
    let mut metadata = Metadata::new();
    metadata.insert(
        "partial_alpha_pixels".to_owned(),
        serde_json::json!(partial_alpha_pixels),
    );
    metadata.insert(
        "partial_alpha_ratio".to_owned(),
        serde_json::json!(partial_alpha_ratio),
    );
    metadata.insert(
        "distinct_partial_alpha_count".to_owned(),
        serde_json::json!(distinct_partial_alpha_count),
    );

    Some(MaterialRegion {
        region_id: "material_000".to_owned(),
        kind: "transparency".to_owned(),
        strategy: "defer_material".to_owned(),
        bbox,
        pixel_count: partial_alpha_pixels,
        confidence,
        source_segment_ids: vec![],
        metadata,
    })
}

fn detect_shadow_material_region(
    raw: &[u8],
    width: u32,
    height: u32,
    visible_pixels: u64,
    fallback_bbox: BoundingBox,
) -> Option<MaterialRegion> {
    let partial_alpha_pixels = count_partial_alpha_pixels(raw);
    let partial_alpha_ratio = ratio(partial_alpha_pixels, visible_pixels);
    let distinct_partial_alpha_count = distinct_partial_alpha_count(raw);
    let dark_partial_alpha_ratio = dark_partial_alpha_ratio(raw);
    if partial_alpha_ratio < 0.18
        || distinct_partial_alpha_count < 16
        || dark_partial_alpha_ratio < 0.5
    {
        return None;
    }

    let bbox = partial_alpha_bbox(raw, width, height).unwrap_or(fallback_bbox);
    let confidence = (partial_alpha_ratio * 0.45
        + (distinct_partial_alpha_count as f64 / 64.0).min(1.0) * 0.35
        + dark_partial_alpha_ratio * 0.20)
        .clamp(0.0, 1.0);
    let mut metadata = Metadata::new();
    metadata.insert(
        "partial_alpha_pixels".to_owned(),
        serde_json::json!(partial_alpha_pixels),
    );
    metadata.insert(
        "partial_alpha_ratio".to_owned(),
        serde_json::json!(partial_alpha_ratio),
    );
    metadata.insert(
        "distinct_partial_alpha_count".to_owned(),
        serde_json::json!(distinct_partial_alpha_count),
    );
    metadata.insert(
        "dark_partial_alpha_ratio".to_owned(),
        serde_json::json!(dark_partial_alpha_ratio),
    );

    Some(MaterialRegion {
        region_id: "material_000".to_owned(),
        kind: "shadow".to_owned(),
        strategy: "defer_material".to_owned(),
        bbox,
        pixel_count: partial_alpha_pixels,
        confidence,
        source_segment_ids: vec![],
        metadata,
    })
}

fn count_partial_alpha_pixels(raw: &[u8]) -> u64 {
    raw.chunks_exact(4)
        .filter(|pixel| pixel[3] != 0 && pixel[3] != 255)
        .count() as u64
}

fn distinct_partial_alpha_count(raw: &[u8]) -> usize {
    let mut alpha_values = BTreeMap::<u8, ()>::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] != 0 && pixel[3] != 255 {
            alpha_values.insert(pixel[3], ());
        }
    }
    alpha_values.len()
}

fn dark_partial_alpha_ratio(raw: &[u8]) -> f64 {
    let mut dark = 0_u64;
    let mut total = 0_u64;
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 || pixel[3] == 255 {
            continue;
        }
        total += 1;
        let luma = 0.2126 * f64::from(pixel[0])
            + 0.7152 * f64::from(pixel[1])
            + 0.0722 * f64::from(pixel[2]);
        if luma < 96.0 {
            dark += 1;
        }
    }
    ratio(dark, total)
}

fn partial_alpha_bbox(raw: &[u8], width: u32, height: u32) -> Option<BoundingBox> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            let alpha = raw[index + 3];
            if alpha == 0 || alpha == 255 {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }

    found.then_some(BoundingBox {
        x: min_x,
        y: min_y,
        width: max_x - min_x + 1,
        height: max_y - min_y + 1,
    })
}

fn visible_bbox(raw: &[u8], width: u32, height: u32) -> Option<BoundingBox> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            if raw[index + 3] == 0 {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }

    found.then_some(BoundingBox {
        x: min_x,
        y: min_y,
        width: max_x - min_x + 1,
        height: max_y - min_y + 1,
    })
}

fn distinct_visible_rgb_count(raw: &[u8]) -> usize {
    let mut colors = BTreeMap::<[u8; 3], ()>::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        colors.insert([pixel[0], pixel[1], pixel[2]], ());
    }
    colors.len()
}

fn dominant_visible_rgb_ratio(raw: &[u8], visible_pixels: u64) -> f64 {
    let mut counts = BTreeMap::<[u8; 3], u64>::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        *counts.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
    }
    ratio(counts.values().copied().max().unwrap_or(0), visible_pixels)
}

fn max_visible_rgb_channel_range(raw: &[u8]) -> u8 {
    let mut min_rgb = [u8::MAX; 3];
    let mut max_rgb = [u8::MIN; 3];
    let mut found = false;

    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        found = true;
        for channel in 0..3 {
            min_rgb[channel] = min_rgb[channel].min(pixel[channel]);
            max_rgb[channel] = max_rgb[channel].max(pixel[channel]);
        }
    }

    if !found {
        return 0;
    }

    (0..3)
        .map(|channel| max_rgb[channel] - min_rgb[channel])
        .max()
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy)]
struct VisibleNeighborTexture {
    mean_delta: f64,
    high_contrast_ratio: f64,
}

fn visible_neighbor_texture(
    raw: &[u8],
    width: u32,
    height: u32,
    bbox: BoundingBox,
) -> VisibleNeighborTexture {
    let mut total_delta = 0.0;
    let mut total_pairs = 0_u64;
    let mut high_contrast_pairs = 0_u64;
    let end_y = (bbox.y + bbox.height).min(height);
    let end_x = (bbox.x + bbox.width).min(width);

    for y in bbox.y..end_y {
        for x in bbox.x..end_x {
            let index = ((y * width + x) * 4) as usize;
            let pixel = &raw[index..index + 4];
            if pixel[3] == 0 {
                continue;
            }

            for (neighbor_x, neighbor_y) in [(x + 1, y), (x, y + 1)] {
                if neighbor_x >= end_x || neighbor_y >= end_y {
                    continue;
                }
                let neighbor_index = ((neighbor_y * width + neighbor_x) * 4) as usize;
                let neighbor = &raw[neighbor_index..neighbor_index + 4];
                if neighbor[3] == 0 {
                    continue;
                }

                let delta = rgb_distance(
                    [
                        f64::from(pixel[0]),
                        f64::from(pixel[1]),
                        f64::from(pixel[2]),
                    ],
                    [
                        f64::from(neighbor[0]),
                        f64::from(neighbor[1]),
                        f64::from(neighbor[2]),
                    ],
                );
                total_delta += delta;
                total_pairs += 1;
                if delta >= 32.0 {
                    high_contrast_pairs += 1;
                }
            }
        }
    }

    VisibleNeighborTexture {
        mean_delta: if total_pairs == 0 {
            0.0
        } else {
            total_delta / total_pairs as f64
        },
        high_contrast_ratio: ratio(high_contrast_pairs, total_pairs),
    }
}

fn gradient_axis_hint(raw: &[u8], width: u32, bbox: BoundingBox) -> (&'static str, f64) {
    let left = mean_visible_rgb_for_column(raw, width, bbox.x, bbox);
    let right = mean_visible_rgb_for_column(raw, width, bbox.x + bbox.width - 1, bbox);
    let top = mean_visible_rgb_for_row(raw, width, bbox.y, bbox);
    let bottom = mean_visible_rgb_for_row(raw, width, bbox.y + bbox.height - 1, bbox);
    let x_delta = left
        .zip(right)
        .map(|(left, right)| rgb_distance(left, right))
        .unwrap_or(0.0);
    let y_delta = top
        .zip(bottom)
        .map(|(top, bottom)| rgb_distance(top, bottom))
        .unwrap_or(0.0);

    if x_delta >= y_delta {
        ("linear_x", x_delta)
    } else {
        ("linear_y", y_delta)
    }
}

fn radial_gradient_center_edge_delta(raw: &[u8], width: u32, bbox: BoundingBox) -> Option<f64> {
    let center_width = (bbox.width / 4).max(1);
    let center_height = (bbox.height / 4).max(1);
    let center_x = bbox.x + (bbox.width - center_width) / 2;
    let center_y = bbox.y + (bbox.height - center_height) / 2;
    let center =
        mean_visible_rgb_for_area(raw, width, center_x, center_y, center_width, center_height)?;
    let edge =
        mean_visible_rgb_for_edge_band(raw, width, bbox, (bbox.width.min(bbox.height) / 8).max(1))?;
    Some(rgb_distance(center, edge))
}

fn mean_visible_rgb_for_area(
    raw: &[u8],
    width: u32,
    x: u32,
    y: u32,
    area_width: u32,
    area_height: u32,
) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for yy in y..y + area_height {
        for xx in x..x + area_width {
            let index = ((yy * width + xx) * 4) as usize;
            let pixel = &raw[index..index + 4];
            if pixel[3] == 0 {
                continue;
            }
            sum[0] += f64::from(pixel[0]);
            sum[1] += f64::from(pixel[1]);
            sum[2] += f64::from(pixel[2]);
            count += 1.0;
        }
    }
    (count > 0.0).then(|| [sum[0] / count, sum[1] / count, sum[2] / count])
}

fn mean_visible_rgb_for_edge_band(
    raw: &[u8],
    width: u32,
    bbox: BoundingBox,
    edge_width: u32,
) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    let right_edge_start = bbox.x + bbox.width.saturating_sub(edge_width);
    let bottom_edge_start = bbox.y + bbox.height.saturating_sub(edge_width);
    for y in bbox.y..bbox.y + bbox.height {
        for x in bbox.x..bbox.x + bbox.width {
            let in_edge_band = x < bbox.x + edge_width
                || x >= right_edge_start
                || y < bbox.y + edge_width
                || y >= bottom_edge_start;
            if !in_edge_band {
                continue;
            }
            let index = ((y * width + x) * 4) as usize;
            let pixel = &raw[index..index + 4];
            if pixel[3] == 0 {
                continue;
            }
            sum[0] += f64::from(pixel[0]);
            sum[1] += f64::from(pixel[1]);
            sum[2] += f64::from(pixel[2]);
            count += 1.0;
        }
    }
    (count > 0.0).then(|| [sum[0] / count, sum[1] / count, sum[2] / count])
}

fn mean_visible_rgb_for_column(
    raw: &[u8],
    width: u32,
    x: u32,
    bbox: BoundingBox,
) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for y in bbox.y..bbox.y + bbox.height {
        let index = ((y * width + x) * 4) as usize;
        let pixel = &raw[index..index + 4];
        if pixel[3] == 0 {
            continue;
        }
        sum[0] += f64::from(pixel[0]);
        sum[1] += f64::from(pixel[1]);
        sum[2] += f64::from(pixel[2]);
        count += 1.0;
    }
    (count > 0.0).then(|| [sum[0] / count, sum[1] / count, sum[2] / count])
}

fn mean_visible_rgb_for_row(raw: &[u8], width: u32, y: u32, bbox: BoundingBox) -> Option<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for x in bbox.x..bbox.x + bbox.width {
        let index = ((y * width + x) * 4) as usize;
        let pixel = &raw[index..index + 4];
        if pixel[3] == 0 {
            continue;
        }
        sum[0] += f64::from(pixel[0]);
        sum[1] += f64::from(pixel[1]);
        sum[2] += f64::from(pixel[2]);
        count += 1.0;
    }
    (count > 0.0).then(|| [sum[0] / count, sum[1] / count, sum[2] / count])
}

fn rgb_distance(left: [f64; 3], right: [f64; 3]) -> f64 {
    let red = left[0] - right[0];
    let green = left[1] - right[1];
    let blue = left[2] - right[2];
    (red * red + green * green + blue * blue).sqrt()
}

fn segment_palette_seeds(palette: &[PaletteEntry], max_entries: usize) -> Vec<PaletteEntry> {
    let mut seeds: Vec<_> = palette
        .iter()
        .filter(|entry| entry.rgba[3] == 255)
        .take(max_entries)
        .cloned()
        .collect();

    if seeds.is_empty() {
        seeds.extend(palette.iter().take(max_entries).cloned());
    }

    seeds
}

fn build_color_family_mask(raw: &[u8], rgba: [u8; 4], tolerance: u8) -> Vec<u8> {
    raw.chunks_exact(4)
        .map(|pixel| {
            if pixel[3] != 0 && rgb_within_tolerance(pixel, rgba, tolerance) {
                255
            } else {
                0
            }
        })
        .collect()
}

fn count_artifact_risk_pixels(raw: &[u8], seeds: &[PaletteEntry], tolerance: u8) -> u64 {
    raw.chunks_exact(4)
        .filter(|pixel| is_artifact_risk_pixel(pixel, seeds, tolerance))
        .count() as u64
}

fn palette_assignment_evidence(
    raw: &[u8],
    seeds: &[PaletteEntry],
    tolerance: u8,
) -> PaletteAssignmentEvidence {
    let mut assigned_visible_pixels = 0_u64;
    let mut unassigned_visible_pixels = 0_u64;

    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }

        if seeds
            .iter()
            .any(|entry| rgb_within_tolerance(pixel, entry.rgba, tolerance))
        {
            assigned_visible_pixels += 1;
        } else {
            unassigned_visible_pixels += 1;
        }
    }

    let visible_pixels = assigned_visible_pixels + unassigned_visible_pixels;
    PaletteAssignmentEvidence {
        assigned_visible_pixels,
        unassigned_visible_pixels,
        assigned_visible_ratio: ratio(assigned_visible_pixels, visible_pixels),
    }
}

fn is_artifact_risk_pixel(pixel: &[u8], seeds: &[PaletteEntry], tolerance: u8) -> bool {
    if pixel[3] == 0 {
        return false;
    }

    pixel[3] < 255
        || !seeds
            .iter()
            .any(|entry| rgb_within_tolerance(pixel, entry.rgba, tolerance))
}

fn rgb_within_tolerance(pixel: &[u8], rgba: [u8; 4], tolerance: u8) -> bool {
    pixel[0].abs_diff(rgba[0]) <= tolerance
        && pixel[1].abs_diff(rgba[1]) <= tolerance
        && pixel[2].abs_diff(rgba[2]) <= tolerance
}

fn rgb_matches_background(pixel: &[u8], background: [u8; 3], tolerance: u8) -> bool {
    pixel[0].abs_diff(background[0]) <= tolerance
        && pixel[1].abs_diff(background[1]) <= tolerance
        && pixel[2].abs_diff(background[2]) <= tolerance
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn count_connected_components(mask: &[u8], width: u32, height: u32) -> u32 {
    let width = width as usize;
    let height = height as usize;
    let mut visited = vec![false; mask.len()];
    let mut components = 0_u32;
    let mut queue = VecDeque::new();

    for y in 0..height {
        for x in 0..width {
            let start = y * width + x;
            if mask[start] == 0 || visited[start] {
                continue;
            }

            components += 1;
            visited[start] = true;
            queue.push_back((x, y));

            while let Some((cx, cy)) = queue.pop_front() {
                let neighbors = [
                    cx.checked_sub(1).map(|nx| (nx, cy)),
                    (cx + 1 < width).then_some((cx + 1, cy)),
                    cy.checked_sub(1).map(|ny| (cx, ny)),
                    (cy + 1 < height).then_some((cx, cy + 1)),
                ];

                for neighbor in neighbors.into_iter().flatten() {
                    let idx = neighbor.1 * width + neighbor.0;
                    if mask[idx] != 0 && !visited[idx] {
                        visited[idx] = true;
                        queue.push_back(neighbor);
                    }
                }
            }
        }
    }

    components
}

fn write_mask_png(
    path: impl AsRef<Path>,
    mask: &[u8],
    width: u32,
    height: u32,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(mask.len() * 4);
    for value in mask {
        rgba.extend_from_slice(&[*value, *value, *value, 255]);
    }
    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn write_overlay_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
    palette: &[PaletteEntry],
) -> Result<(), RasterError> {
    let mut palette_index = BTreeMap::new();
    for (index, entry) in palette.iter().enumerate() {
        palette_index.insert(entry.rgba, index);
    }

    let colors = overlay_colors();
    let mut overlay = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        let rgba = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if rgba[3] == 0 {
            overlay.extend_from_slice(&[0, 0, 0, 0]);
        } else if let Some(index) = palette_index.get(&rgba) {
            let color = colors[*index % colors.len()];
            overlay.extend_from_slice(&color);
        } else {
            overlay.extend_from_slice(&[80, 80, 80, 255]);
        }
    }

    let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_vec(width, height, overlay)
        .ok_or(RasterError::ImageBufferAllocation { width, height })?;
    buffer
        .save(path)
        .map_err(|err| RasterError::Image(err.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlphaClass {
    Partial,
}

fn write_alpha_class_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
    alpha_class: AlphaClass,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        let selected = match alpha_class {
            AlphaClass::Partial => pixel[3] > 0 && pixel[3] < 255,
        };
        let value = if selected { 255 } else { 0 };
        rgba.extend_from_slice(&[value, value, value, 255]);
    }

    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn write_ignored_background_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
    background: Option<[u8; 3]>,
    tolerance: u8,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        let selected = background
            .map(|background| pixel[3] != 0 && rgb_matches_background(pixel, background, tolerance))
            .unwrap_or(pixel[3] == 0);
        let value = if selected { 255 } else { 0 };
        rgba.extend_from_slice(&[value, value, value, 255]);
    }

    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn write_artifact_risk_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
    seeds: &[PaletteEntry],
    tolerance: u8,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        if is_artifact_risk_pixel(pixel, seeds, tolerance) {
            rgba.extend_from_slice(&[245, 158, 11, 255]);
        } else {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        }
    }

    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn write_deferred_material_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            rgba.extend_from_slice(&[130, 80, 223, 180]);
        }
    }

    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn write_palette_assignment_png(
    path: impl AsRef<Path>,
    raw: &[u8],
    width: u32,
    height: u32,
    seeds: &[PaletteEntry],
    tolerance: u8,
) -> Result<(), RasterError> {
    let mut rgba = Vec::with_capacity(raw.len());
    for pixel in raw.chunks_exact(4) {
        rgba.extend_from_slice(&palette_assignment_pixel(pixel, seeds, tolerance));
    }

    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| RasterError::Image(err.to_string()))
}

fn palette_assignment_pixel(pixel: &[u8], seeds: &[PaletteEntry], tolerance: u8) -> [u8; 4] {
    if pixel[3] == 0 {
        return [0, 0, 0, 0];
    }

    seeds
        .iter()
        .find(|entry| rgb_within_tolerance(pixel, entry.rgba, tolerance))
        .map(|entry| [entry.rgba[0], entry.rgba[1], entry.rgba[2], 255])
        .unwrap_or([245, 158, 11, 255])
}

fn overlay_colors() -> &'static [[u8; 4]] {
    &[
        [31, 111, 235, 255],
        [215, 58, 73, 255],
        [45, 164, 78, 255],
        [191, 57, 137, 255],
        [245, 158, 11, 255],
        [130, 80, 223, 255],
        [10, 127, 131, 255],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_single_connected_component() {
        let mask = vec![255, 255, 0, 0];
        assert_eq!(count_connected_components(&mask, 2, 2), 1);
    }

    #[test]
    fn counts_disconnected_components() {
        let mask = vec![255, 0, 0, 255];
        assert_eq!(count_connected_components(&mask, 2, 2), 2);
    }

    #[test]
    fn hex_color_includes_alpha() {
        assert_eq!(rgba_to_hex([1, 2, 3, 255]), "#010203ff");
    }

    #[test]
    fn color_family_mask_includes_antialias_coverage() {
        let raw = vec![31, 111, 235, 255, 32, 112, 236, 64, 120, 10, 10, 255];
        let mask = build_color_family_mask(&raw, [31, 111, 235, 255], 8);
        assert_eq!(mask, vec![255, 255, 0]);
    }

    #[test]
    fn artifact_risk_marks_partial_alpha_and_unassigned_pixels() {
        let seeds = vec![PaletteEntry {
            color: "#1f6febff".to_owned(),
            rgba: [31, 111, 235, 255],
            pixel_count: 1,
        }];
        let raw = vec![
            31, 111, 235, 255, // assigned
            32, 112, 236, 64, // partial alpha
            180, 10, 10, 255, // unassigned
            0, 0, 0, 0, // transparent
        ];
        assert_eq!(count_artifact_risk_pixels(&raw, &seeds, 8), 2);
    }

    #[test]
    fn palette_assignment_evidence_counts_visible_assignment() {
        let seeds = vec![PaletteEntry {
            color: "#1f6febff".to_owned(),
            rgba: [31, 111, 235, 255],
            pixel_count: 1,
        }];
        let raw = vec![
            31, 111, 235, 255, // assigned
            32, 112, 236, 64, // assigned partial alpha
            180, 10, 10, 255, // unassigned
            0, 0, 0, 0, // transparent
        ];

        let evidence = palette_assignment_evidence(&raw, &seeds, 8);
        assert_eq!(evidence.assigned_visible_pixels, 2);
        assert_eq!(evidence.unassigned_visible_pixels, 1);
        assert_eq!(evidence.assigned_visible_ratio, 2.0 / 3.0);
    }

    #[test]
    fn palette_assignment_normalizes_assigned_pixels_and_marks_unassigned_pixels() {
        let seeds = vec![PaletteEntry {
            color: "#1f6febff".to_owned(),
            rgba: [31, 111, 235, 255],
            pixel_count: 1,
        }];

        assert_eq!(
            palette_assignment_pixel(&[32, 112, 236, 64], &seeds, 8),
            [31, 111, 235, 255]
        );
        assert_eq!(
            palette_assignment_pixel(&[180, 10, 10, 255], &seeds, 8),
            [245, 158, 11, 255]
        );
        assert_eq!(
            palette_assignment_pixel(&[0, 0, 0, 0], &seeds, 8),
            [0, 0, 0, 0]
        );
    }

    #[test]
    fn ratio_handles_empty_totals() {
        assert_eq!(ratio(3, 6), 0.5);
        assert_eq!(ratio(1, 0), 0.0);
    }

    #[test]
    fn correction_operations_annotate_uncertainty_evidence() {
        assert!(correction_operations_for_evidence(0, 0, 0.0, 0.0, &[]).is_empty());

        let operations = correction_operations_for_evidence(2, 3, 0.2, 0.3, &[]);
        assert_eq!(operations.len(), 1);
        assert_eq!(
            operations[0].operation_type,
            CorrectionOperationType::AnnotateUncertainty
        );
        assert_eq!(operations[0].outputs[0].target_id, "region_artifact_risk");
        assert_eq!(operations[0].metadata["partial_alpha_pixels"], 2);
        assert_eq!(operations[0].metadata["artifact_risk_pixels"], 3);
    }

    #[test]
    fn image_evidence_reports_antialias_ratios() {
        let path = std::env::temp_dir().join(format!(
            "morphea-antialias-evidence-{}.png",
            std::process::id()
        ));
        let raw = vec![
            31, 111, 235, 255, // opaque visible
            31, 111, 235, 128, // partial visible
            180, 10, 10, 255, // opaque unassigned
            0, 0, 0, 0, // transparent
        ];
        image::save_buffer_with_format(
            &path,
            &raw,
            2,
            2,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();

        let bundle = analyze_raster_to_layer_mask_bundle(
            "antialias-test",
            &path,
            None,
            LayerMaskOptions {
                max_palette_entries: 1,
                color_tolerance: 8,
                background: None,
                emit_masks: false,
                emit_overlay: false,
            },
        )
        .unwrap();

        assert_eq!(bundle.image.visible_pixels, 3);
        assert_eq!(bundle.image.antialias.opaque_visible_pixels, 2);
        assert_eq!(bundle.image.antialias.partial_alpha_pixels, 1);
        assert_eq!(bundle.image.antialias.partial_alpha_ratio, 1.0 / 3.0);
        assert_eq!(bundle.image.antialias.artifact_risk_ratio, 2.0 / 3.0);
        assert_eq!(bundle.image.palette_assignment.assigned_visible_pixels, 2);
        assert_eq!(bundle.image.palette_assignment.unassigned_visible_pixels, 1);
        assert_eq!(
            bundle.image.palette_assignment.assigned_visible_ratio,
            2.0 / 3.0
        );
        assert_eq!(bundle.correction_operations.len(), 1);
        assert_eq!(
            bundle.correction_operations[0].operation_type,
            CorrectionOperationType::AnnotateUncertainty
        );

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn detects_smooth_gradient_as_deferred_material() {
        let path = std::env::temp_dir().join(format!(
            "morphea-gradient-material-{}.png",
            std::process::id()
        ));
        let width = 48;
        let height = 24;
        let mut raw = Vec::with_capacity(width * height * 4);
        for _y in 0..height {
            for x in 0..width {
                let t = x as f64 / (width - 1) as f64;
                let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                raw.extend_from_slice(&[red, green, blue, 255]);
            }
        }
        image::save_buffer_with_format(
            &path,
            &raw,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();

        let bundle = analyze_raster_to_layer_mask_bundle(
            "gradient-material-test",
            &path,
            None,
            LayerMaskOptions {
                max_palette_entries: 16,
                color_tolerance: 8,
                background: None,
                emit_masks: false,
                emit_overlay: false,
            },
        )
        .unwrap();

        assert_eq!(bundle.material_regions.len(), 1);
        assert_eq!(bundle.material_regions[0].kind, "gradient");
        assert_eq!(bundle.material_regions[0].strategy, "defer_material");
        assert_eq!(
            bundle.material_regions[0].metadata["axis_hint"],
            serde_json::json!("linear_x")
        );
        assert!(bundle.correction_operations.iter().any(|operation| {
            operation.operation_id == "op_defer_material_000"
                && operation.metadata["material_kind"] == serde_json::json!("gradient")
        }));

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn detects_radial_gradient_as_deferred_material() {
        let path = std::env::temp_dir().join(format!(
            "morphea-radial-gradient-material-{}.png",
            std::process::id()
        ));
        let width = 64;
        let height = 64;
        let center_x = (width - 1) as f64 / 2.0;
        let center_y = (height - 1) as f64 / 2.0;
        let max_radius = (center_x.powi(2) + center_y.powi(2)).sqrt();
        let mut raw = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let distance =
                    ((x as f64 - center_x).powi(2) + (y as f64 - center_y).powi(2)).sqrt();
                let t = (distance / max_radius).clamp(0.0, 1.0);
                let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                raw.extend_from_slice(&[red, green, blue, 255]);
            }
        }
        image::save_buffer_with_format(
            &path,
            &raw,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();

        let bundle = analyze_raster_to_layer_mask_bundle(
            "radial-gradient-material-test",
            &path,
            None,
            LayerMaskOptions {
                max_palette_entries: 16,
                color_tolerance: 8,
                background: None,
                emit_masks: false,
                emit_overlay: false,
            },
        )
        .unwrap();

        assert_eq!(bundle.material_regions.len(), 1);
        assert_eq!(bundle.material_regions[0].kind, "gradient");
        assert_eq!(bundle.material_regions[0].strategy, "defer_material");
        assert_eq!(
            bundle.material_regions[0].metadata["axis_hint"],
            serde_json::json!("radial")
        );
        assert!(
            bundle.material_regions[0].metadata["radial_center_edge_delta"]
                .as_f64()
                .unwrap()
                > 48.0
        );

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn two_color_blocks_are_not_deferred_material() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 191, 57, 137, 255, 191, 57, 137, 255, 31, 111,
            235, 255, 31, 111, 235, 255, 191, 57, 137, 255, 191, 57, 137, 255,
        ];
        let regions = detect_deferred_material_regions(&raw, 4, 2, 8);
        assert!(regions.is_empty());
    }

    #[test]
    fn detects_soft_shadow_as_deferred_material() {
        let width = 32;
        let height = 32;
        let mut raw = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let alpha = (((x + y) % 32) * 7 + 24).min(248) as u8;
                raw.extend_from_slice(&[0, 0, 0, alpha]);
            }
        }

        let regions = detect_deferred_material_regions(&raw, width as u32, height as u32, 1024);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].kind, "shadow");
        assert_eq!(regions[0].strategy, "defer_material");
        assert!(
            regions[0].metadata["distinct_partial_alpha_count"]
                .as_u64()
                .unwrap()
                >= 16
        );
    }

    #[test]
    fn detects_flat_translucent_region_as_deferred_material() {
        let mut raw = Vec::with_capacity(32 * 32 * 4);
        for _ in 0..32 * 32 {
            raw.extend_from_slice(&[22, 163, 74, 128]);
        }
        let regions = detect_deferred_material_regions(&raw, 32, 32, 1024);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].kind, "transparency");
        assert_eq!(regions[0].strategy, "defer_material");
        assert_eq!(
            regions[0].metadata["partial_alpha_ratio"],
            serde_json::json!(1.0)
        );
    }

    #[test]
    fn detects_textured_island_as_raster_fallback_material() {
        let width = 32;
        let height = 32;
        let mut raw = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let red = 24 + ((x * 53 + y * 97) % 208) as u8;
                let green = 24 + ((x * 149 + y * 37 + 73) % 208) as u8;
                let blue = 24 + ((x * 83 + y * 191 + 29) % 208) as u8;
                raw.extend_from_slice(&[red, green, blue, 255]);
            }
        }

        let regions = detect_deferred_material_regions(&raw, width as u32, height as u32, 1024);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].kind, "raster_unsuitable");
        assert_eq!(regions[0].strategy, "raster_fallback");
        assert!(
            regions[0].metadata["high_contrast_neighbor_ratio"]
                .as_f64()
                .unwrap()
                >= 0.06
        );
    }

    #[test]
    fn low_amplitude_noise_is_not_deferred_material() {
        let width = 32;
        let height = 32;
        let mut raw = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let base = [194_i16, 65_i16, 12_i16];
                let delta = ((x * 73 + y * 151) % 9) as i16 - 4;
                raw.extend_from_slice(&[
                    (base[0] + delta).clamp(0, 255) as u8,
                    (base[1] - delta).clamp(0, 255) as u8,
                    (base[2] + delta / 2).clamp(0, 255) as u8,
                    255,
                ]);
            }
        }

        let regions = detect_deferred_material_regions(&raw, width as u32, height as u32, 1024);
        assert!(regions.is_empty());
    }

    #[test]
    fn background_option_ignores_configured_color() {
        let path = std::env::temp_dir().join(format!(
            "morphea-background-evidence-{}.png",
            std::process::id()
        ));
        let raw = vec![
            255, 255, 255, 255, // ignored background
            31, 111, 235, 255, // visible foreground
            255, 255, 255, 255, // ignored background
            0, 0, 0, 0, // transparent
        ];
        image::save_buffer_with_format(
            &path,
            &raw,
            2,
            2,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();

        let bundle = analyze_raster_to_layer_mask_bundle(
            "background-test",
            &path,
            None,
            LayerMaskOptions {
                max_palette_entries: 4,
                color_tolerance: 8,
                background: Some([255, 255, 255]),
                emit_masks: false,
                emit_overlay: false,
            },
        )
        .unwrap();

        assert_eq!(bundle.image.visible_pixels, 1);
        assert_eq!(bundle.palette.len(), 1);
        assert_eq!(bundle.palette[0].rgba, [31, 111, 235, 255]);
        assert_eq!(
            bundle.metadata["ignored_background"],
            serde_json::json!("#ffffff")
        );
        assert_eq!(bundle.metadata["ignored_background_pixels"], 2);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn background_evidence_recovers_composited_edge_alpha() {
        let raw = vec![
            255, 255, 255, 255, // background
            143, 183, 245, 255, // 50% #1f6feb over white
            31, 111, 235, 255, // foreground
            31, 111, 235, 255, // foreground
        ];

        let effective = raster_evidence_input(&raw, Some([255, 255, 255]), 8);

        assert_eq!(&effective[0..4], &[255, 255, 255, 0]);
        assert_eq!(&effective[4..7], &[31, 111, 235]);
        assert!((120..=136).contains(&effective[7]));
        assert_eq!(&effective[8..12], &[31, 111, 235, 255]);
    }

    #[test]
    fn background_evidence_ignores_low_contrast_channels() {
        let raw = vec![
            15, 23, 42, 255, // background
            45, 44, 42, 255, // low-alpha #fbbf24 over dark background
            251, 191, 36, 255, // foreground
            251, 191, 36, 255, // foreground
        ];

        let effective = raster_evidence_input(&raw, Some([15, 23, 42]), 8);

        assert_eq!(&effective[0..4], &[15, 23, 42, 0]);
        assert_eq!(&effective[4..7], &[251, 191, 36]);
        assert!((24..=40).contains(&effective[7]));
        assert_eq!(&effective[8..12], &[251, 191, 36, 255]);
    }

    #[test]
    fn mask_iou_scores_overlap() {
        let a = vec![255, 255, 0, 0];
        let b = vec![255, 0, 255, 0];
        assert_eq!(mask_iou(&a, &b), 1.0 / 3.0);
    }

    #[test]
    fn union_masks_combines_shape_masks() {
        let masks = vec![vec![255, 0, 0, 0], vec![0, 0, 255, 0]];
        assert_eq!(union_masks(&masks), vec![255, 0, 255, 0]);
    }
}
