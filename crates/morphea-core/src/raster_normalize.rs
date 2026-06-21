use crate::schema::Metadata;
use image::{ImageBuffer, Rgba};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RasterNormalizeError {
    #[error("image error: {0}")]
    Image(String),
    #[error("could not create image buffer {width}x{height}")]
    ImageBufferAllocation { width: u32, height: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoRasterNormalizeOptions {
    pub background: Option<[u8; 3]>,
    pub color_tolerance: u8,
    pub max_palette_candidates: usize,
}

impl Default for LogoRasterNormalizeOptions {
    fn default() -> Self {
        Self {
            background: None,
            color_tolerance: 8,
            max_palette_candidates: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoRasterNormalizeReport {
    pub mode: String,
    pub input_width: u32,
    pub input_height: u32,
    pub scaled: bool,
    pub color_distance: String,
    pub original_color_count: usize,
    pub normalized_color_count: usize,
    pub palette_candidate_count: usize,
    pub background_candidate: Option<String>,
    pub background_source: Option<String>,
    pub background_pixels: u64,
    pub foreground_pixels: u64,
    pub remapped_pixels: u64,
    pub remapped_pixel_ratio: f64,
    pub denoised_pixels: u64,
    pub denoised_pixel_ratio: f64,
    pub antialias_boundary_pixels: u64,
    pub antialias_boundary_ratio: f64,
    pub palette_candidates: Vec<LogoPaletteCandidate>,
}

impl LogoRasterNormalizeReport {
    pub fn metadata(&self) -> Metadata {
        serde_json::to_value(self)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .map(|object| object.into_iter().collect())
            .unwrap_or_default()
    }

    pub fn background_rgb(&self) -> Option<[u8; 3]> {
        self.background_candidate.as_deref().and_then(hex_to_rgb)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoPaletteCandidate {
    pub color: String,
    pub pixel_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogoRasterNormalizeOutput {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub report: LogoRasterNormalizeReport,
}

#[derive(Debug, Clone, Copy)]
struct WeightedColor {
    rgba: [u8; 4],
    count: u64,
}

pub fn normalize_logo_raster_file(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    options: LogoRasterNormalizeOptions,
) -> Result<LogoRasterNormalizeReport, RasterNormalizeError> {
    let image = image::open(input_path.as_ref())
        .map_err(|err| RasterNormalizeError::Image(err.to_string()))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let output = normalize_logo_rgba(image.as_raw(), width, height, options);
    let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(width, height, output.rgba.clone())
            .ok_or(RasterNormalizeError::ImageBufferAllocation { width, height })?;
    buffer
        .save(output_path.as_ref())
        .map_err(|err| RasterNormalizeError::Image(err.to_string()))?;
    Ok(output.report)
}

pub fn normalize_logo_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    options: LogoRasterNormalizeOptions,
) -> LogoRasterNormalizeOutput {
    let original_color_count = exact_color_count(raw);
    let background = options
        .background
        .map(|rgb| (rgb, "configured".to_owned()))
        .or_else(|| estimate_border_background(raw, width, height));
    let background_rgb = background.as_ref().map(|(rgb, _)| *rgb);
    let foreground_histogram = foreground_histogram(raw, background_rgb, options.color_tolerance);
    let palette = dynamic_palette_candidates(
        &foreground_histogram,
        background_rgb,
        options.color_tolerance,
        options.max_palette_candidates.max(1),
    );
    let fallback_foreground = foreground_histogram
        .first()
        .map(|color| color.rgba)
        .unwrap_or([0, 0, 0, 255]);
    let palette = if palette.is_empty() {
        vec![WeightedColor {
            rgba: fallback_foreground,
            count: 0,
        }]
    } else {
        palette
    };

    let mut normalized = Vec::with_capacity(raw.len());
    let mut background_pixels = 0_u64;
    let mut foreground_pixels = 0_u64;
    let mut remapped_pixels = 0_u64;
    let mut antialias_boundary_pixels = 0_u64;
    for pixel in raw.chunks_exact(4) {
        let rgba = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if rgba[3] == 0 {
            normalized.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        if let Some(background_rgb) = background_rgb {
            if rgb_distance_sq([rgba[0], rgba[1], rgba[2]], background_rgb)
                <= background_threshold_sq(options.color_tolerance)
            {
                background_pixels += 1;
                normalized.extend_from_slice(&[
                    background_rgb[0],
                    background_rgb[1],
                    background_rgb[2],
                    255,
                ]);
                if rgba[0..3] != background_rgb {
                    remapped_pixels += 1;
                }
                continue;
            }
        }

        foreground_pixels += 1;
        let mapped = nearest_palette_color(rgba, &palette);
        if rgba != mapped {
            remapped_pixels += 1;
            if !palette.iter().any(|seed| {
                rgb_distance_sq(
                    [rgba[0], rgba[1], rgba[2]],
                    [seed.rgba[0], seed.rgba[1], seed.rgba[2]],
                ) <= foreground_assignment_threshold_sq(options.color_tolerance)
            }) {
                antialias_boundary_pixels += 1;
            }
        }
        normalized.extend_from_slice(&mapped);
    }

    let mut denoised_pixels =
        denoise_isolated_pixels(&mut normalized, width, height, background_rgb);
    denoised_pixels +=
        remove_small_color_components(&mut normalized, width, height, background_rgb);
    let normalized_color_count = exact_color_count(&normalized);
    let visible_pixels = background_pixels + foreground_pixels;
    let report = LogoRasterNormalizeReport {
        mode: "logo".to_owned(),
        input_width: width,
        input_height: height,
        scaled: false,
        color_distance: "rgb+oklab_merge".to_owned(),
        original_color_count,
        normalized_color_count,
        palette_candidate_count: palette.len(),
        background_candidate: background.as_ref().map(|(rgb, _)| rgb_to_hex(*rgb)),
        background_source: background.as_ref().map(|(_, source)| source.clone()),
        background_pixels,
        foreground_pixels,
        remapped_pixels,
        remapped_pixel_ratio: ratio(remapped_pixels, visible_pixels),
        denoised_pixels,
        denoised_pixel_ratio: ratio(denoised_pixels, foreground_pixels),
        antialias_boundary_pixels,
        antialias_boundary_ratio: ratio(antialias_boundary_pixels, foreground_pixels),
        palette_candidates: palette
            .iter()
            .map(|candidate| LogoPaletteCandidate {
                color: rgba_to_hex(candidate.rgba),
                pixel_count: candidate.count,
            })
            .collect(),
    };

    LogoRasterNormalizeOutput {
        width,
        height,
        rgba: normalized,
        report,
    }
}

fn foreground_histogram(
    raw: &[u8],
    background: Option<[u8; 3]>,
    tolerance: u8,
) -> Vec<WeightedColor> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        let rgb = [pixel[0], pixel[1], pixel[2]];
        if let Some(background) = background {
            if rgb_distance_sq(rgb, background) <= background_threshold_sq(tolerance) {
                continue;
            }
        }
        let rgba = [
            quantize_channel(pixel[0]),
            quantize_channel(pixel[1]),
            quantize_channel(pixel[2]),
            255,
        ];
        *counts.entry(rgba).or_default() += 1;
    }
    let mut colors: Vec<_> = counts
        .into_iter()
        .map(|(rgba, count)| WeightedColor { rgba, count })
        .collect();
    colors.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.rgba.cmp(&right.rgba))
    });
    colors
}

fn dynamic_palette_candidates(
    histogram: &[WeightedColor],
    background: Option<[u8; 3]>,
    tolerance: u8,
    max_candidates: usize,
) -> Vec<WeightedColor> {
    let total = histogram
        .iter()
        .map(|color| color.count)
        .sum::<u64>()
        .max(1);
    let min_count = (total / 2000).max(3);
    let mut palette: Vec<WeightedColor> = vec![];
    for color in histogram {
        if color.count < min_count && palette.len() >= 2 {
            continue;
        }
        if let Some(background) = background {
            if rgb_distance_sq([color.rgba[0], color.rgba[1], color.rgba[2]], background)
                <= background_threshold_sq(tolerance)
            {
                continue;
            }
        }
        if let Some(existing_index) = palette.iter().position(|seed| {
            palette_colors_should_merge(
                [color.rgba[0], color.rgba[1], color.rgba[2]],
                [seed.rgba[0], seed.rgba[1], seed.rgba[2]],
                tolerance,
            )
        }) {
            palette[existing_index].count += color.count;
            continue;
        }
        palette.push(*color);
        if palette.len() >= max_candidates {
            break;
        }
    }
    palette
}

fn nearest_palette_color(rgba: [u8; 4], palette: &[WeightedColor]) -> [u8; 4] {
    palette
        .iter()
        .min_by_key(|candidate| {
            rgb_distance_sq(
                [rgba[0], rgba[1], rgba[2]],
                [candidate.rgba[0], candidate.rgba[1], candidate.rgba[2]],
            )
        })
        .map(|candidate| candidate.rgba)
        .unwrap_or(rgba)
}

fn denoise_isolated_pixels(
    raw: &mut [u8],
    width: u32,
    height: u32,
    background: Option<[u8; 3]>,
) -> u64 {
    if width < 3 || height < 3 {
        return 0;
    }
    let original = raw.to_vec();
    let mut changed = 0_u64;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = pixel_index(width, x, y);
            let color = rgba_at(&original, index);
            if color[3] == 0 || background.is_some_and(|background| color[0..3] == background) {
                continue;
            }
            let mut same_neighbors = 0_u8;
            let mut neighbor_counts: BTreeMap<[u8; 4], u8> = BTreeMap::new();
            for ny in y - 1..=y + 1 {
                for nx in x - 1..=x + 1 {
                    if nx == x && ny == y {
                        continue;
                    }
                    let neighbor = rgba_at(&original, pixel_index(width, nx, ny));
                    if neighbor == color {
                        same_neighbors += 1;
                    }
                    if neighbor[3] != 0 {
                        *neighbor_counts.entry(neighbor).or_default() += 1;
                    }
                }
            }
            if same_neighbors > 1 {
                continue;
            }
            if let Some((replacement, count)) = neighbor_counts.into_iter().max_by(
                |(left_color, left_count), (right_color, right_count)| {
                    left_count
                        .cmp(right_count)
                        .then_with(|| right_color.cmp(left_color))
                },
            ) {
                if count >= 4 && replacement != color {
                    raw[index..index + 4].copy_from_slice(&replacement);
                    changed += 1;
                }
            }
        }
    }
    changed
}

fn remove_small_color_components(
    raw: &mut [u8],
    width: u32,
    height: u32,
    background: Option<[u8; 3]>,
) -> u64 {
    let pixel_count = (width as usize).saturating_mul(height as usize);
    let min_component_area = (pixel_count / 20_000).clamp(8, 96);
    let original = raw.to_vec();
    let mut visited = vec![false; pixel_count];
    let mut changed = 0_u64;
    let mut queue = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let flat_index = (y * width + x) as usize;
            if visited[flat_index] {
                continue;
            }
            visited[flat_index] = true;
            let color = rgba_at(&original, flat_index * 4);
            if color[3] == 0 || background.is_some_and(|background| color[0..3] == background) {
                continue;
            }
            queue.clear();
            queue.push((x, y));
            let mut cursor = 0;
            while cursor < queue.len() {
                let (cx, cy) = queue[cursor];
                cursor += 1;
                for (nx, ny) in cardinal_neighbors(cx, cy, width, height) {
                    let neighbor_flat_index = (ny * width + nx) as usize;
                    if visited[neighbor_flat_index] {
                        continue;
                    }
                    let neighbor = rgba_at(&original, neighbor_flat_index * 4);
                    if neighbor == color {
                        visited[neighbor_flat_index] = true;
                        queue.push((nx, ny));
                    }
                }
            }
            if queue.len() >= min_component_area {
                continue;
            }
            let replacement =
                replacement_color_for_component(&original, width, height, &queue, color)
                    .or_else(|| background.map(|rgb| [rgb[0], rgb[1], rgb[2], 255]));
            let Some(replacement) = replacement else {
                continue;
            };
            if replacement == color {
                continue;
            }
            for (cx, cy) in &queue {
                let index = pixel_index(width, *cx, *cy);
                raw[index..index + 4].copy_from_slice(&replacement);
                changed += 1;
            }
        }
    }
    changed
}

fn replacement_color_for_component(
    raw: &[u8],
    width: u32,
    height: u32,
    component: &[(u32, u32)],
    color: [u8; 4],
) -> Option<[u8; 4]> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for (x, y) in component {
        for (nx, ny) in cardinal_neighbors(*x, *y, width, height) {
            let neighbor = rgba_at(raw, pixel_index(width, nx, ny));
            if neighbor[3] != 0 && neighbor != color {
                *counts.entry(neighbor).or_default() += 1;
            }
        }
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

fn cardinal_neighbors(x: u32, y: u32, width: u32, height: u32) -> Vec<(u32, u32)> {
    let mut neighbors = Vec::with_capacity(4);
    if x > 0 {
        neighbors.push((x - 1, y));
    }
    if y > 0 {
        neighbors.push((x, y - 1));
    }
    if x + 1 < width {
        neighbors.push((x + 1, y));
    }
    if y + 1 < height {
        neighbors.push((x, y + 1));
    }
    neighbors
}

fn estimate_border_background(raw: &[u8], width: u32, height: u32) -> Option<([u8; 3], String)> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut buckets: BTreeMap<[u8; 3], (u64, [u64; 3])> = BTreeMap::new();
    let mut border_pixels = 0_u64;
    for y in 0..height {
        for x in 0..width {
            if x != 0 && y != 0 && x + 1 != width && y + 1 != height {
                continue;
            }
            let pixel = rgba_at(raw, pixel_index(width, x, y));
            if pixel[3] == 0 {
                continue;
            }
            border_pixels += 1;
            let bucket = [
                quantize_background_channel(pixel[0]),
                quantize_background_channel(pixel[1]),
                quantize_background_channel(pixel[2]),
            ];
            let entry = buckets.entry(bucket).or_insert((0, [0, 0, 0]));
            entry.0 += 1;
            entry.1[0] += u64::from(pixel[0]);
            entry.1[1] += u64::from(pixel[1]);
            entry.1[2] += u64::from(pixel[2]);
        }
    }
    let (count, sums) = buckets.into_values().max_by_key(|(count, _)| *count)?;
    if border_pixels == 0 || count * 100 / border_pixels < 35 {
        return None;
    }
    Some((
        [
            (sums[0] / count) as u8,
            (sums[1] / count) as u8,
            (sums[2] / count) as u8,
        ],
        "border".to_owned(),
    ))
}

fn exact_color_count(raw: &[u8]) -> usize {
    raw.chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
        .collect::<BTreeSet<_>>()
        .len()
}

fn pixel_index(width: u32, x: u32, y: u32) -> usize {
    ((y * width + x) * 4) as usize
}

fn rgba_at(raw: &[u8], index: usize) -> [u8; 4] {
    [raw[index], raw[index + 1], raw[index + 2], raw[index + 3]]
}

fn quantize_channel(value: u8) -> u8 {
    ((u16::from(value) + 8) / 16 * 16).min(255) as u8
}

fn quantize_background_channel(value: u8) -> u8 {
    ((u16::from(value) + 16) / 32 * 32).min(255) as u8
}

fn rgb_distance_sq(left: [u8; 3], right: [u8; 3]) -> u32 {
    let red = i32::from(left[0]) - i32::from(right[0]);
    let green = i32::from(left[1]) - i32::from(right[1]);
    let blue = i32::from(left[2]) - i32::from(right[2]);
    (red * red + green * green + blue * blue) as u32
}

fn palette_colors_should_merge(left: [u8; 3], right: [u8; 3], tolerance: u8) -> bool {
    rgb_distance_sq(left, right) <= palette_merge_threshold_sq(tolerance)
        || oklab_distance_sq(left, right) <= palette_merge_threshold_oklab_sq(tolerance)
}

fn oklab_distance_sq(left: [u8; 3], right: [u8; 3]) -> f32 {
    let left = rgb_to_oklab(left);
    let right = rgb_to_oklab(right);
    let lightness = left[0] - right[0];
    let a = left[1] - right[1];
    let b = left[2] - right[2];
    lightness * lightness + a * a + b * b
}

fn rgb_to_oklab(rgb: [u8; 3]) -> [f32; 3] {
    let red = srgb_channel_to_linear(rgb[0]);
    let green = srgb_channel_to_linear(rgb[1]);
    let blue = srgb_channel_to_linear(rgb[2]);

    let l = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
    let m = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let s = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();

    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn srgb_channel_to_linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn ratio(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn background_threshold_sq(tolerance: u8) -> u32 {
    let threshold = u32::from(tolerance).max(10) + 18;
    threshold * threshold * 3
}

fn foreground_assignment_threshold_sq(tolerance: u8) -> u32 {
    let threshold = u32::from(tolerance).max(10) + 18;
    threshold * threshold * 3
}

fn palette_merge_threshold_sq(tolerance: u8) -> u32 {
    let threshold = u32::from(tolerance).max(10) + 34;
    threshold * threshold * 3
}

fn palette_merge_threshold_oklab_sq(tolerance: u8) -> f32 {
    let threshold = (f32::from(tolerance.max(10)) + 34.0) / 255.0 * 0.45;
    threshold * threshold
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn rgba_to_hex(rgba: [u8; 4]) -> String {
    rgb_to_hex([rgba[0], rgba[1], rgba[2]])
}

fn hex_to_rgb(value: &str) -> Option<[u8; 3]> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&value[0..2], 16).ok()?,
        u8::from_str_radix(&value[2..4], 16).ok()?,
        u8::from_str_radix(&value[4..6], 16).ok()?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_normalizer_collapses_antialias_colors_without_downscaling() {
        let width = 8;
        let height = 4;
        let mut raw = vec![];
        for _ in 0..(width * height) {
            raw.extend_from_slice(&[255, 255, 255, 255]);
        }
        for y in 1..3 {
            for x in 2..6 {
                let index = pixel_index(width, x, y);
                raw[index..index + 4].copy_from_slice(&[8, 60, 120, 255]);
            }
        }
        raw[pixel_index(width, 1, 1)..pixel_index(width, 1, 1) + 4]
            .copy_from_slice(&[190, 205, 225, 255]);
        raw[pixel_index(width, 6, 1)..pixel_index(width, 6, 1) + 4]
            .copy_from_slice(&[62, 102, 150, 255]);

        let output =
            normalize_logo_rgba(&raw, width, height, LogoRasterNormalizeOptions::default());

        assert_eq!(output.width, width);
        assert_eq!(output.height, height);
        assert!(!output.report.scaled);
        assert_eq!(output.report.color_distance, "rgb+oklab_merge");
        assert!(output.report.original_color_count > output.report.normalized_color_count);
        assert!(output.report.normalized_color_count <= 3);
        assert_eq!(output.report.background_source.as_deref(), Some("border"));
        assert!(output.report.palette_candidate_count >= 1);
        assert!(output.report.remapped_pixel_ratio > 0.0);
        assert!(output.report.antialias_boundary_ratio <= 1.0);
        assert!(output.report.denoised_pixel_ratio <= 1.0);
    }

    #[test]
    fn logo_normalizer_merges_perceptually_close_palette_candidates() {
        let width = 6;
        let height = 4;
        let mut raw = vec![];
        for _ in 0..(width * height) {
            raw.extend_from_slice(&[255, 255, 255, 255]);
        }
        for y in 1..3 {
            for x in 1..3 {
                let index = pixel_index(width, x, y);
                raw[index..index + 4].copy_from_slice(&[160, 64, 64, 255]);
            }
            for x in 3..5 {
                let index = pixel_index(width, x, y);
                raw[index..index + 4].copy_from_slice(&[176, 16, 0, 255]);
            }
        }
        assert!(
            rgb_distance_sq([160, 64, 64], [176, 16, 0])
                > palette_merge_threshold_sq(LogoRasterNormalizeOptions::default().color_tolerance)
        );

        let output =
            normalize_logo_rgba(&raw, width, height, LogoRasterNormalizeOptions::default());

        assert_eq!(output.report.color_distance, "rgb+oklab_merge");
        assert_eq!(output.report.palette_candidate_count, 1);
    }
}
