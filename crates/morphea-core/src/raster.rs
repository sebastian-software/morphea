use crate::fixtures::GroundTruth;
use crate::schema::{
    ArtifactKind, ArtifactRef, CorrectionOperation, CorrectionOperationType, CorrectionTarget,
    CorrectionTargetKind, Metadata, SCHEMA_VERSION, default_schema_version,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerMaskOptions {
    pub max_palette_entries: usize,
    pub color_tolerance: u8,
    pub emit_masks: bool,
    pub emit_overlay: bool,
}

impl Default for LayerMaskOptions {
    fn default() -> Self {
        Self {
            max_palette_entries: 16,
            color_tolerance: 8,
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
    let correction_operations = correction_operations_for_evidence(
        uncertain_pixels,
        artifact_risk_pixels,
        partial_alpha_ratio,
        artifact_risk_ratio,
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
            write_alpha_class_png(
                &ignored_background_path,
                raw,
                width,
                height,
                AlphaClass::Transparent,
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
        overlays,
        correction_operations,
        metadata: Metadata::new(),
    })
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
) -> Vec<CorrectionOperation> {
    if uncertain_pixels == 0 && artifact_risk_pixels == 0 {
        return vec![];
    }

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

    vec![CorrectionOperation {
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
    }]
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
        .map(|pixel| {
            if pixel[0] > 0 || pixel[3] > 0 && pixel[0] > 0 {
                255
            } else {
                0
            }
        })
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
    Transparent,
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
            AlphaClass::Transparent => pixel[3] == 0,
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
        assert!(correction_operations_for_evidence(0, 0, 0.0, 0.0).is_empty());

        let operations = correction_operations_for_evidence(2, 3, 0.2, 0.3);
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
