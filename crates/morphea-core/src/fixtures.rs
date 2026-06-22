use crate::schema::{
    ArtifactKind, ArtifactRef, Metadata, SchemaError, default_schema_version,
    validate_artifact_ref_extension, validate_schema_version,
};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FixtureError {
    #[error("fixture metadata file does not exist: {0}")]
    MissingMetadata(String),
    #[error("fixture artifact does not exist: {0}")]
    MissingArtifact(String),
    #[error("fixture already exists: {0}")]
    AlreadyExists(String),
    #[error("duplicate fixture id `{fixture_id}` in `{first}` and `{second}`")]
    DuplicateFixtureId {
        fixture_id: String,
        first: String,
        second: String,
    },
    #[error("fixture id mismatch: manifest has `{manifest}`, ground truth has `{ground_truth}`")]
    FixtureIdMismatch {
        manifest: String,
        ground_truth: String,
    },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("svg parse error: {0}")]
    SvgParse(String),
    #[error("could not allocate {width}x{height} pixmap")]
    PixmapAllocation { width: u32, height: u32 },
    #[error("render error: {0}")]
    Render(String),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Schema(#[from] SchemaError),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub fixture_id: String,
    pub title: String,
    pub family: String,
    pub source_svg: String,
    #[serde(default)]
    pub inputs: Vec<RasterInput>,
    pub ground_truth: String,
    pub expected_metrics: String,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterInput {
    pub path: String,
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroundTruth {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub fixture_id: String,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub palette: Vec<String>,
    #[serde(default)]
    pub shapes: Vec<ShapeTruth>,
    #[serde(default)]
    pub groups: Vec<GroupTruth>,
    #[serde(default)]
    pub topology: TopologyTruth,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            width: 512,
            height: 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeTruth {
    pub shape_id: String,
    pub kind: String,
    #[serde(default)]
    pub expected_strategy: String,
    #[serde(default)]
    pub params: Metadata,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_mask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amodal_mask: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupTruth {
    pub group_id: String,
    #[serde(default)]
    pub children: Vec<String>,
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "metadata_is_empty")]
    pub metadata: Metadata,
}

fn metadata_is_empty(metadata: &Metadata) -> bool {
    metadata.is_empty()
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TopologyTruth {
    #[serde(default)]
    pub connected_components: u32,
    #[serde(default)]
    pub holes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpectedMetrics {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub fixture_id: String,
    #[serde(default)]
    pub gates: Vec<MetricGate>,
    #[serde(default)]
    pub expected_primitives: Vec<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricDirection {
    Max,
    Min,
    Equal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricGate {
    pub metric: String,
    pub direction: MetricDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub blocking: bool,
}

impl FixtureManifest {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        require_extension("source_svg", &self.source_svg, ".svg")?;
        require_extension("ground_truth", &self.ground_truth, ".json")?;
        require_extension("expected_metrics", &self.expected_metrics, ".json")?;

        let mut raster_sizes = BTreeSet::new();
        for input in &self.inputs {
            require_extension("inputs.path", &input.path, ".png")?;
            if input.width == 0 || input.height == 0 {
                return Err(SchemaError::InvalidFixtureRasterDimensions {
                    path: input.path.clone(),
                });
            }
            if !raster_sizes.insert((input.width, input.height)) {
                return Err(SchemaError::DuplicateFixtureRasterSize {
                    width: input.width,
                    height: input.height,
                });
            }
        }
        for artifact in &self.artifacts {
            validate_artifact_ref_extension(artifact)?;
        }

        Ok(())
    }
}

fn require_extension(
    field: &'static str,
    path: &str,
    extension: &'static str,
) -> Result<(), SchemaError> {
    if path.ends_with(extension) {
        Ok(())
    } else {
        Err(SchemaError::InvalidFixtureFileExtension {
            field,
            path: path.to_owned(),
            extension,
        })
    }
}

impl ExpectedMetrics {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        for gate in &self.gates {
            let Some(value) = gate.value else {
                continue;
            };
            if !value.is_finite() || value < 0.0 {
                return Err(SchemaError::InvalidExpectedMetricGateValue {
                    metric: gate.metric.clone(),
                });
            }
        }
        Ok(())
    }
}

impl GroundTruth {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;

        let mut shape_ids = BTreeSet::new();
        for shape in &self.shapes {
            if !shape_ids.insert(shape.shape_id.clone()) {
                return Err(SchemaError::DuplicateGroundTruthShapeId {
                    shape_id: shape.shape_id.clone(),
                });
            }
        }

        let mut group_ids = BTreeSet::new();
        for group in &self.groups {
            if !group_ids.insert(group.group_id.clone()) {
                return Err(SchemaError::DuplicateGroundTruthGroupId {
                    group_id: group.group_id.clone(),
                });
            }
            for child in &group.children {
                if !shape_ids.contains(child) {
                    return Err(SchemaError::UnknownGroundTruthGroupChild {
                        group_id: group.group_id.clone(),
                        shape_id: child.clone(),
                    });
                }
            }
        }

        Ok(())
    }
}

pub struct FixtureBundle {
    pub base_path: PathBuf,
    pub manifest: FixtureManifest,
    pub ground_truth: GroundTruth,
    pub expected_metrics: ExpectedMetrics,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedFixtureSummary {
    pub fixture_id: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCorpusSummary {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub fixture_count: usize,
    pub fixtures: Vec<GeneratedFixtureSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureDirectory {
    pub fixture_id: String,
    pub path: PathBuf,
}

impl FixtureBundle {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, FixtureError> {
        let path = path.as_ref();
        let manifest_path = path.join("manifest.json");
        if !manifest_path.exists() {
            return Err(FixtureError::MissingMetadata(
                manifest_path.display().to_string(),
            ));
        }

        let manifest: FixtureManifest = read_json(&manifest_path)?;
        manifest.validate()?;
        assert_artifact_exists(path, &manifest.source_svg)?;
        assert_artifact_exists(path, &manifest.ground_truth)?;
        assert_artifact_exists(path, &manifest.expected_metrics)?;
        for input in &manifest.inputs {
            assert_artifact_exists(path, &input.path)?;
        }

        let ground_truth: GroundTruth = read_json(path.join(&manifest.ground_truth))?;
        ground_truth.validate()?;
        let expected_metrics: ExpectedMetrics = read_json(path.join(&manifest.expected_metrics))?;
        expected_metrics.validate()?;

        if manifest.fixture_id != ground_truth.fixture_id {
            return Err(FixtureError::FixtureIdMismatch {
                manifest: manifest.fixture_id,
                ground_truth: ground_truth.fixture_id,
            });
        }

        if manifest.fixture_id != expected_metrics.fixture_id {
            return Err(FixtureError::FixtureIdMismatch {
                manifest: manifest.fixture_id,
                ground_truth: expected_metrics.fixture_id,
            });
        }

        Ok(Self {
            base_path: path.to_path_buf(),
            manifest,
            ground_truth,
            expected_metrics,
        })
    }
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: impl AsRef<Path>) -> Result<T, FixtureError> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn discover_fixture_directories(
    root: impl AsRef<Path>,
) -> Result<Vec<FixtureDirectory>, FixtureError> {
    let root = root.as_ref();
    let mut fixtures = vec![];
    let mut fixture_paths_by_id = BTreeMap::<String, PathBuf>::new();

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() || !path.join("manifest.json").exists() {
            continue;
        }

        let manifest: FixtureManifest = read_json(path.join("manifest.json"))?;
        validate_schema_version(&manifest.schema_version)?;
        if let Some(first_path) =
            fixture_paths_by_id.insert(manifest.fixture_id.clone(), path.clone())
        {
            return Err(FixtureError::DuplicateFixtureId {
                fixture_id: manifest.fixture_id,
                first: first_path.display().to_string(),
                second: path.display().to_string(),
            });
        }
        fixtures.push(FixtureDirectory {
            fixture_id: manifest.fixture_id,
            path,
        });
    }

    fixtures.sort_by(|a, b| a.fixture_id.cmp(&b.fixture_id));
    Ok(fixtures)
}

fn assert_artifact_exists(base: &Path, artifact: &str) -> Result<(), FixtureError> {
    let path = base.join(artifact);
    if path.exists() {
        Ok(())
    } else {
        Err(FixtureError::MissingArtifact(path.display().to_string()))
    }
}

pub fn manifest_artifacts() -> Vec<ArtifactRef> {
    vec![
        ArtifactRef {
            kind: ArtifactKind::SourceSvg,
            path: "source.svg".to_owned(),
            width: None,
            height: None,
            sha256: None,
        },
        ArtifactRef {
            kind: ArtifactKind::GroundTruth,
            path: "ground_truth.json".to_owned(),
            width: None,
            height: None,
            sha256: None,
        },
        ArtifactRef {
            kind: ArtifactKind::ExpectedMetrics,
            path: "expected_metrics.json".to_owned(),
            width: None,
            height: None,
            sha256: None,
        },
    ]
}

pub fn generate_minimal_golden_set(
    output_dir: impl AsRef<Path>,
    force: bool,
) -> Result<GeneratedCorpusSummary, FixtureError> {
    let output_dir = output_dir.as_ref();
    fs::create_dir_all(output_dir)?;

    let specs = minimal_fixture_specs();
    let mut fixtures = Vec::with_capacity(specs.len());
    for spec in specs {
        let fixture_dir = output_dir.join(spec.fixture_id);
        write_fixture(&fixture_dir, spec, force)?;
        fixtures.push(GeneratedFixtureSummary {
            fixture_id: spec.fixture_id.to_owned(),
            path: fixture_dir.display().to_string(),
        });
    }

    Ok(GeneratedCorpusSummary {
        schema_version: default_schema_version(),
        fixture_count: fixtures.len(),
        fixtures,
    })
}

fn write_fixture(
    fixture_dir: &Path,
    spec: &'static PrimitiveFixtureSpec,
    force: bool,
) -> Result<(), FixtureError> {
    if fixture_dir.exists() && !force {
        return Err(FixtureError::AlreadyExists(
            fixture_dir.display().to_string(),
        ));
    }

    fs::create_dir_all(fixture_dir)?;

    let svg = spec.source_svg();
    fs::write(fixture_dir.join("source.svg"), &svg)?;
    for input in spec.input_rasters() {
        render_svg_to_png_with_degradation(
            &svg,
            fixture_dir.join(input.path),
            input.width,
            input.height,
            input.degradation,
        )?;
    }
    render_svg_to_png(&svg, fixture_dir.join("preview.png"), 256, 256)?;
    fs::create_dir_all(fixture_dir.join("masks"))?;
    for (index, mask_svg) in spec.visible_mask_svgs().into_iter().enumerate() {
        render_visible_mask_png(
            &mask_svg,
            fixture_dir.join(format!("masks/visible_shape_{index:03}.png")),
            512,
            512,
        )?;
    }
    for (index, mask_svg) in spec.amodal_mask_svgs() {
        render_visible_mask_png(
            &mask_svg,
            fixture_dir.join(format!("masks/amodal_shape_{index:03}.png")),
            512,
            512,
        )?;
    }

    let manifest = spec.manifest();
    let ground_truth = spec.ground_truth();
    let expected_metrics = spec.expected_metrics();

    write_json(fixture_dir.join("manifest.json"), &manifest)?;
    write_json(fixture_dir.join("ground_truth.json"), &ground_truth)?;
    write_json(fixture_dir.join("expected_metrics.json"), &expected_metrics)?;

    Ok(())
}

fn write_json(path: PathBuf, value: &impl Serialize) -> Result<(), FixtureError> {
    let encoded = serde_json::to_string_pretty(value)?;
    fs::write(path, encoded)?;
    Ok(())
}

pub fn render_svg_to_rgba(svg: &str, width: u32, height: u32) -> Result<Vec<u8>, FixtureError> {
    let tree = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default())
        .map_err(|err| FixtureError::SvgParse(err.to_string()))?;
    let mut pixmap =
        Pixmap::new(width, height).ok_or(FixtureError::PixmapAllocation { width, height })?;
    let source_size = tree.size();
    let scale_x = width as f32 / source_size.width();
    let scale_y = height as f32 / source_size.height();
    resvg::render(
        &tree,
        Transform::from_scale(scale_x, scale_y),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap.take_demultiplied())
}

fn render_svg_to_png(
    svg: &str,
    path: impl AsRef<Path>,
    width: u32,
    height: u32,
) -> Result<(), FixtureError> {
    render_svg_to_png_with_degradation(svg, path, width, height, None)
}

fn render_svg_to_png_with_degradation(
    svg: &str,
    path: impl AsRef<Path>,
    width: u32,
    height: u32,
    degradation: Option<RasterDegradation>,
) -> Result<(), FixtureError> {
    let mut rgba = render_svg_to_rgba(svg, width, height)?;
    match degradation {
        Some(RasterDegradation::PaletteReduced) => reduce_rgba_palette(&mut rgba),
        Some(RasterDegradation::BoxBlurred { radius }) => {
            apply_rgba_box_blur(&mut rgba, width, height, radius);
        }
        Some(RasterDegradation::Noisy { amplitude }) => {
            apply_visible_rgb_noise(&mut rgba, width, amplitude);
        }
        Some(RasterDegradation::JpegCompressed { quality }) => {
            compress_rgba_rgb_as_jpeg(&mut rgba, width, height, quality)?;
        }
        None => {}
    }
    save_rgba_png(path, &rgba, width, height)
}

fn save_rgba_png(
    path: impl AsRef<Path>,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<(), FixtureError> {
    image::save_buffer_with_format(
        path,
        rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))
}

fn reduce_rgba_palette(rgba: &mut [u8]) {
    for pixel in rgba.chunks_exact_mut(4) {
        if pixel[3] == 0 {
            continue;
        }
        pixel[0] = reduce_palette_channel(pixel[0]);
        pixel[1] = reduce_palette_channel(pixel[1]);
        pixel[2] = reduce_palette_channel(pixel[2]);
    }
}

fn reduce_palette_channel(value: u8) -> u8 {
    let bucket = ((u16::from(value) + 17) / 34).min(7);
    (bucket * 34).min(255) as u8
}

fn apply_rgba_box_blur(rgba: &mut [u8], width: u32, height: u32, radius: u8) {
    if radius == 0 {
        return;
    }

    let source = rgba.to_vec();
    let width = width as usize;
    let height = height as usize;
    let radius = usize::from(radius);

    for y in 0..height {
        let min_y = y.saturating_sub(radius);
        let max_y = (y + radius).min(height - 1);
        for x in 0..width {
            let min_x = x.saturating_sub(radius);
            let max_x = (x + radius).min(width - 1);
            let mut totals = [0_u32; 4];
            let mut count = 0_u32;

            for sample_y in min_y..=max_y {
                for sample_x in min_x..=max_x {
                    let sample_base = (sample_y * width + sample_x) * 4;
                    for channel in 0..4 {
                        totals[channel] += u32::from(source[sample_base + channel]);
                    }
                    count += 1;
                }
            }

            let base = (y * width + x) * 4;
            for channel in 0..4 {
                rgba[base + channel] = ((totals[channel] + count / 2) / count) as u8;
            }
        }
    }
}

fn apply_visible_rgb_noise(rgba: &mut [u8], width: u32, amplitude: u8) {
    if amplitude == 0 {
        return;
    }

    let span = u32::from(amplitude) * 2 + 1;
    for (index, pixel) in rgba.chunks_exact_mut(4).enumerate() {
        if pixel[3] == 0 {
            continue;
        }

        let x = index as u32 % width;
        let y = index as u32 / width;
        for (channel_index, channel) in pixel[0..3].iter_mut().enumerate() {
            let raw = (x * 73 + y * 151 + channel_index as u32 * 41) % span;
            let delta = raw as i16 - i16::from(amplitude);
            *channel = (i16::from(*channel) + delta).clamp(0, 255) as u8;
        }
    }
}

fn compress_rgba_rgb_as_jpeg(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<(), FixtureError> {
    let mut rgb = Vec::with_capacity((u64::from(width) * u64::from(height) * 3) as usize);
    for pixel in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&pixel[0..3]);
    }

    let mut encoded = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, quality);
    encoder
        .encode(&rgb, width, height, image::ColorType::Rgb8.into())
        .map_err(|err| FixtureError::Render(err.to_string()))?;

    let decoded = image::load_from_memory_with_format(&encoded, image::ImageFormat::Jpeg)
        .map_err(|err| FixtureError::Render(err.to_string()))?
        .to_rgb8();
    for (pixel, compressed) in rgba
        .chunks_exact_mut(4)
        .zip(decoded.as_raw().chunks_exact(3))
    {
        pixel[0] = compressed[0];
        pixel[1] = compressed[1];
        pixel[2] = compressed[2];
    }

    Ok(())
}

fn render_visible_mask_png(
    svg: &str,
    path: impl AsRef<Path>,
    width: u32,
    height: u32,
) -> Result<(), FixtureError> {
    let rgba = render_svg_to_rgba(svg, width, height)?;
    let mut mask = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        let value = if pixel[3] == 0 { 0 } else { 255 };
        mask.extend_from_slice(&[value, value, value, 255]);
    }
    image::save_buffer_with_format(
        path,
        &mask,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))
}

#[derive(Debug, Clone)]
struct PrimitiveFixtureSpec {
    fixture_id: &'static str,
    title: &'static str,
    primitive_kind: &'static str,
    family: &'static str,
    svg_body: &'static str,
    palette: &'static [&'static str],
    fill: Option<&'static str>,
    stroke: Option<&'static str>,
    connected_components: u32,
    holes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RasterDegradation {
    BoxBlurred { radius: u8 },
    JpegCompressed { quality: u8 },
    Noisy { amplitude: u8 },
    PaletteReduced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FixtureRasterInput {
    path: &'static str,
    width: u32,
    height: u32,
    degradation: Option<RasterDegradation>,
}

#[derive(Debug, Clone, PartialEq)]
struct StrokeCenterlinePath {
    kind: &'static str,
    points: Vec<[f64; 2]>,
}

fn parse_path_centerline(data: &str) -> Option<StrokeCenterlinePath> {
    parse_move_line_path(data).or_else(|| parse_axis_aligned_arc_path(data))
}

fn parse_move_line_path(data: &str) -> Option<StrokeCenterlinePath> {
    let normalized = data
        .chars()
        .map(|ch| {
            if matches!(ch, 'M' | 'm' | 'L' | 'l' | ',') {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>();
    let values = normalized
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if values.len() < 4 || values.len() % 2 != 0 {
        return None;
    }
    let points = values
        .chunks_exact(2)
        .map(|chunk| [chunk[0], chunk[1]])
        .collect::<Vec<_>>();
    Some(StrokeCenterlinePath {
        kind: if points.len() > 2 { "polyline" } else { "line" },
        points,
    })
}

fn parse_axis_aligned_arc_path(data: &str) -> Option<StrokeCenterlinePath> {
    let normalized = data
        .chars()
        .map(|ch| {
            if matches!(ch, 'M' | 'm' | 'A' | 'a' | ',') {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>();
    let values = normalized
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if values.len() != 9 {
        return None;
    }
    let start = [values[0], values[1]];
    let rx = values[2];
    let ry = values[3];
    let x_axis_rotation = values[4];
    let large_arc_flag = values[5];
    let sweep_flag = values[6];
    let end = [values[7], values[8]];
    if (rx - ry).abs() > 0.001 || x_axis_rotation.abs() > 0.001 || large_arc_flag.abs() > 0.001 {
        return None;
    }
    let radius = rx;
    let horizontal = (start[1] - end[1]).abs() <= 0.001 && (end[0] - start[0]).abs() > 0.001;
    let vertical = (start[0] - end[0]).abs() <= 0.001 && (end[1] - start[1]).abs() > 0.001;
    if horizontal || vertical {
        let expected_radius = if horizontal {
            (end[0] - start[0]).abs() / 2.0
        } else {
            (end[1] - start[1]).abs() / 2.0
        };
        if (expected_radius - radius).abs() > 0.001 {
            return None;
        }

        let center = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
        return Some(StrokeCenterlinePath {
            kind: "arc",
            points: circular_arc_points(start, end, center, sweep_flag >= 0.5)?,
        });
    }

    let quarter_arc = ((end[0] - start[0]).abs() - radius).abs() <= 0.001
        && ((end[1] - start[1]).abs() - radius).abs() <= 0.001;
    if !quarter_arc {
        return None;
    }

    let sweep = sweep_flag >= 0.5;
    for center in [[start[0], end[1]], [end[0], start[1]]] {
        if let Some(points) = circular_arc_points(start, end, center, sweep) {
            return Some(StrokeCenterlinePath {
                kind: "arc",
                points,
            });
        }
    }

    None
}

fn circular_arc_points(
    start: [f64; 2],
    end: [f64; 2],
    center: [f64; 2],
    sweep_flag: bool,
) -> Option<Vec<[f64; 2]>> {
    const SAMPLE_COUNT: usize = 9;
    let cx = center[0];
    let cy = center[1];
    let start_radius =
        ((start[0] - cx).mul_add(start[0] - cx, (start[1] - cy) * (start[1] - cy))).sqrt();
    let end_radius = ((end[0] - cx).mul_add(end[0] - cx, (end[1] - cy) * (end[1] - cy))).sqrt();
    if (start_radius - end_radius).abs() > 0.001 {
        return None;
    }
    let radius = start_radius;
    let start_angle = (cy - start[1]).atan2(start[0] - cx);
    let mut end_angle = (cy - end[1]).atan2(end[0] - cx);
    if sweep_flag {
        while end_angle >= start_angle {
            end_angle -= std::f64::consts::TAU;
        }
    } else {
        while end_angle <= start_angle {
            end_angle += std::f64::consts::TAU;
        }
    }
    if (end_angle - start_angle).abs() > std::f64::consts::PI + 0.001 {
        return None;
    }

    Some(
        (0..SAMPLE_COUNT)
            .map(|index| {
                let t = index as f64 / (SAMPLE_COUNT - 1) as f64;
                let angle = start_angle + (end_angle - start_angle) * t;
                [cx + radius * angle.cos(), cy - radius * angle.sin()]
            })
            .collect(),
    )
}

fn points_to_path_data(points: &str) -> Option<String> {
    let mut path = String::new();
    for (index, point) in points.split_whitespace().enumerate() {
        let (x, y) = point.split_once(',')?;
        if index == 0 {
            path.push_str(&format!("M{x} {y}"));
        } else {
            path.push_str(&format!(" L{x} {y}"));
        }
    }
    (!path.is_empty()).then(|| format!("{path} Z"))
}

impl PrimitiveFixtureSpec {
    fn source_svg(&self) -> String {
        let body = self.source_body();
        self.svg_for_body(&body)
    }

    fn source_body(&self) -> String {
        if self.primitive_kind == "deferred_raster_island_material" {
            return raster_island_material_body();
        }
        self.svg_body.to_owned()
    }

    fn svg_for_body(&self, body: &str) -> String {
        self.svg_for_body_with_background(body, self.background())
    }

    fn mask_svg_for_body(&self, body: &str) -> String {
        self.svg_for_body_with_background(body, None)
    }

    fn svg_for_body_with_background(&self, body: &str, background: Option<&str>) -> String {
        let background_rect = background
            .map(|color| format!(r##"  <rect width="512" height="512" fill="{color}"/>"##))
            .unwrap_or_else(|| {
                r##"  <rect width="512" height="512" fill="#ffffff" fill-opacity="0"/>"##.to_owned()
            });
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
{background_rect}
{}
</svg>
"##,
            body
        )
    }

    fn visible_mask_svgs(&self) -> Vec<String> {
        if self.primitive_kind == "occlusion_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 128 A128 128 0 1 1 224 384 A128 128 0 1 1 224 128 Z M224 128 H400 V384 H224 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="224" y="128" width="176" height="256" fill="#000000"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "occlusion_circle_behind_circle_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 128 A128 128 0 1 1 224 384 A128 128 0 1 1 224 128 Z M320 160 A96 96 0 1 0 320 352 A96 96 0 1 0 320 160 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="320" cy="256" r="96" fill="#000000"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "occlusion_ellipse_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 160 A144 96 0 1 1 224 352 A144 96 0 1 1 224 160 Z M224 160 H408 V352 H224 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="224" y="160" width="184" height="192" fill="#000000"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "occlusion_circle_behind_ellipse_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 128 A128 128 0 1 1 224 384 A128 128 0 1 1 224 128 Z M320 176 A112 80 0 1 0 320 336 A112 80 0 1 0 320 176 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="320" cy="256" rx="112" ry="80" fill="#000000"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "occlusion_ellipse_behind_circle_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 160 A144 96 0 1 1 224 352 A144 96 0 1 1 224 160 Z M320 104 A80 80 0 1 0 320 264 A80 80 0 1 0 320 104 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="320" cy="184" r="80" fill="#000000"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "occlusion_ellipse_behind_ellipse_pair" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#000000" fill-rule="evenodd" d="M224 160 A144 96 0 1 1 224 352 A144 96 0 1 1 224 160 Z M320 112 A112 72 0 1 0 320 256 A112 72 0 1 0 320 112 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="320" cy="184" rx="112" ry="72" fill="#000000"/>"##,
                ),
            ];
        }
        if self.is_deferred_material() {
            return vec![self.mask_svg_for_body(
                r##"  <rect id="shape_000_visible" x="112" y="152" width="288" height="208" fill="#ffffff"/>"##,
            )];
        }
        if self.primitive_kind == "foreground_circle_on_rectangle"
            || self.primitive_kind == "foreground_circle_on_white_rectangle"
        {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M112 136 H400 V376 H112 Z M256 184 A72 72 0 1 0 256 328 A72 72 0 1 0 256 184 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="256" cy="256" r="72" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_rectangle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M280 192 H360 V288 H280 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="280" y="192" width="80" height="96" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_rectangle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M88 136 H424 V368 H88 Z M144 208 H272 V296 H144 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="144" y="208" width="128" height="88" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_ellipse_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M384 256 A80 56 0 1 0 224 256 A80 56 0 1 0 384 256 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="304" cy="256" rx="80" ry="56" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_circle_on_ellipse" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M416 256 A160 104 0 1 0 96 256 A160 104 0 1 0 416 256 Z M344 248 A56 56 0 1 0 232 248 A56 56 0 1 0 344 248 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="288" cy="248" r="56" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_ellipse_on_ellipse" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M416 256 A160 104 0 1 0 96 256 A160 104 0 1 0 416 256 Z M376 252 A72 44 0 1 0 232 252 A72 44 0 1 0 376 252 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="304" cy="252" rx="72" ry="44" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_rectangle_on_ellipse" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M416 256 A160 104 0 1 0 96 256 A160 104 0 1 0 416 256 Z M260 208 H348 V296 H260 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="260" y="208" width="88" height="88" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_triangle_on_ellipse" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M416 256 A160 104 0 1 0 96 256 A160 104 0 1 0 416 256 Z M256 168 L300 336 L212 336 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,168 300,336 212,336" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_polygon_on_ellipse" {
            let points = self
                .foreground_polygon_on_ellipse_points()
                .expect("foreground polygon ellipse fixture must declare points");
            let foreground_path =
                points_to_path_data(points).expect("foreground polygon ellipse points are valid");
            return vec![
                self.mask_svg_for_body(&format!(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M416 256 A160 104 0 1 0 96 256 A160 104 0 1 0 416 256 Z {foreground_path}"/>"##
                )),
                self.mask_svg_for_body(&format!(
                    r##"  <polygon id="shape_001_visible" points="{points}" fill="#ffffff"/>"##
                )),
            ];
        }
        if self.primitive_kind == "foreground_circle_on_circle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M400 256 A144 144 0 1 0 112 256 A144 144 0 1 0 400 256 Z M352 244 A52 52 0 1 0 248 244 A52 52 0 1 0 352 244 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="300" cy="244" r="52" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_ellipse_on_circle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M400 256 A144 144 0 1 0 112 256 A144 144 0 1 0 400 256 Z M376 252 A72 44 0 1 0 232 252 A72 44 0 1 0 376 252 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="304" cy="252" rx="72" ry="44" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_rectangle_on_circle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M400 256 A144 144 0 1 0 112 256 A144 144 0 1 0 400 256 Z M276 210 H356 V302 H276 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="276" y="210" width="80" height="92" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_polygon_on_circle" {
            let points = self
                .foreground_polygon_on_circle_points()
                .expect("foreground polygon circle fixture must declare points");
            let foreground_path =
                points_to_path_data(points).expect("foreground polygon circle points are valid");
            return vec![
                self.mask_svg_for_body(&format!(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M400 256 A144 144 0 1 0 112 256 A144 144 0 1 0 400 256 Z {foreground_path}"/>"##
                )),
                self.mask_svg_for_body(&format!(
                    r##"  <polygon id="shape_001_visible" points="{points}" fill="#ffffff"/>"##
                )),
            ];
        }
        if self.primitive_kind == "foreground_offset_ellipse_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M392 248 A72 48 0 1 0 248 248 A72 48 0 1 0 392 248 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="320" cy="248" rx="72" ry="48" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_circle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 136 H416 V376 H96 Z M304 184 A72 72 0 1 0 304 328 A72 72 0 1 0 304 184 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="304" cy="256" r="72" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_small_circle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M88 160 H424 V352 H88 Z M236 224 A48 48 0 1 0 140 224 A48 48 0 1 0 236 224 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="188" cy="224" r="48" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_triangle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M256 168 L300 336 L212 336 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,168 300,336 212,336" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_diamond_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M256 168 L344 256 L256 344 L168 256 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,168 344,256 256,344 168,256" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_triangle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M304 160 L368 320 L240 320 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="304,160 368,320 240,320" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_pentagon_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M304 160 L384 221 L353 320 L255 320 L224 221 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="304,160 384,221 353,320 255,320 224,221" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_hexagon_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M304 160 L372 200 L372 280 L304 320 L236 280 L236 200 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="304,160 372,200 372,280 304,320 236,280 236,200" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_rotated_rectangle_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M242 171 L356 237 L318 313 L204 247 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="242,171 356,237 318,313 204,247" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_offset_star_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z M304 160 L333 239 L420 240 L350 289 L375 368 L304 321 L233 368 L258 289 L188 240 L275 239 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="304,160 333,239 420,240 350,289 375,368 304,321 233,368 258,289 188,240 275,239" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_pentagon_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M256 176 L328 231 L300 320 L212 320 L184 231 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,176 328,231 300,320 212,320 184,231" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_hexagon_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M256 176 L324 216 L324 296 L256 336 L188 296 L188 216 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,176 324,216 324,296 256,336 188,296 188,216" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "foreground_star_on_rectangle" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M96 144 H416 V368 H96 Z M256 152 L285 231 L372 232 L302 281 L327 360 L256 313 L185 360 L210 281 L140 232 L227 231 Z"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <polygon id="shape_001_visible" points="256,152 285,231 372,232 302,281 327,360 256,313 185,360 210,281 140,232 227,231" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.is_foreground_irregular_polygon() {
            let points = self
                .foreground_irregular_polygon_points()
                .expect("foreground irregular polygon points are defined");
            let polygon_path =
                points_to_path_data(points).expect("foreground irregular polygon points are valid");
            let base_body = format!(
                r##"  <path id="shape_000_visible" fill="#ffffff" fill-rule="evenodd" d="M80 128 H432 V384 H80 Z {polygon_path}"/>"##
            );
            let foreground_body = format!(
                r##"  <polygon id="shape_001_visible" points="{points}" fill="#ffffff"/>"##
            );
            return vec![
                self.mask_svg_for_body(&base_body),
                self.mask_svg_for_body(&foreground_body),
            ];
        }
        if self.primitive_kind == "same_color_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <rect id="shape_000_visible" x="128" y="176" width="256" height="96" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="208" y="96" width="96" height="320" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_three_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <rect id="shape_000_visible" x="104" y="208" width="304" height="96" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="152" y="128" width="80" height="256" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_002_visible" x="304" y="128" width="80" height="256" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_offset_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <rect id="shape_000_visible" x="104" y="192" width="272" height="96" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="248" y="112" width="96" height="256" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_circle_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <circle id="shape_000_visible" cx="162" cy="256" r="96" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <circle id="shape_001_visible" cx="350" cy="256" r="96" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_t_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <rect id="shape_000_visible" x="104" y="128" width="304" height="96" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <rect id="shape_001_visible" x="208" y="128" width="96" height="256" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_ellipse_overlap_ambiguity" {
            return vec![
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_000_visible" cx="176" cy="256" rx="104" ry="80" fill="#ffffff"/>"##,
                ),
                self.mask_svg_for_body(
                    r##"  <ellipse id="shape_001_visible" cx="336" cy="256" rx="104" ry="80" fill="#ffffff"/>"##,
                ),
            ];
        }
        if self.primitive_kind == "same_color_polygon_overlap_ambiguity" {
            return self
                .svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| self.mask_svg_for_body(line))
                .collect();
        }
        if self.is_multi_shape() {
            self.svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| self.mask_svg_for_body(line))
                .collect()
        } else {
            vec![self.mask_svg_for_body(self.svg_body)]
        }
    }

    fn amodal_mask_svgs(&self) -> Vec<(usize, String)> {
        if self.primitive_kind == "occlusion_pair"
            || self.primitive_kind == "occlusion_circle_behind_circle_pair"
            || self.primitive_kind == "occlusion_circle_behind_ellipse_pair"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <circle id="shape_000_amodal" cx="224" cy="256" r="128" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "occlusion_ellipse_pair"
            || self.primitive_kind == "occlusion_ellipse_behind_circle_pair"
            || self.primitive_kind == "occlusion_ellipse_behind_ellipse_pair"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <ellipse id="shape_000_amodal" cx="224" cy="256" rx="144" ry="96" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_circle_on_rectangle"
            || self.primitive_kind == "foreground_circle_on_white_rectangle"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="112" y="136" width="288" height="240" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_ellipse_on_rectangle"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="96" y="144" width="320" height="224" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_circle_on_ellipse"
            || self.primitive_kind == "foreground_ellipse_on_ellipse"
            || self.primitive_kind == "foreground_rectangle_on_ellipse"
            || self.primitive_kind == "foreground_triangle_on_ellipse"
            || self.primitive_kind == "foreground_polygon_on_ellipse"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <ellipse id="shape_000_amodal" cx="256" cy="256" rx="160" ry="104" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_circle_on_circle"
            || self.primitive_kind == "foreground_ellipse_on_circle"
            || self.primitive_kind == "foreground_rectangle_on_circle"
            || self.primitive_kind == "foreground_polygon_on_circle"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <circle id="shape_000_amodal" cx="256" cy="256" r="144" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_offset_rectangle_on_rectangle" {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="88" y="136" width="336" height="232" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_offset_ellipse_on_rectangle" {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="80" y="128" width="352" height="256" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_offset_circle_on_rectangle" {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="96" y="136" width="320" height="240" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_small_circle_on_rectangle" {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="88" y="160" width="336" height="192" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_offset_triangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_offset_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_rotated_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_star_on_rectangle"
            || self.is_foreground_irregular_polygon()
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="80" y="128" width="352" height="256" fill="#000000"/>"##,
                ),
            )]
        } else if self.primitive_kind == "foreground_triangle_on_rectangle"
            || self.primitive_kind == "foreground_diamond_on_rectangle"
            || self.primitive_kind == "foreground_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_star_on_rectangle"
        {
            vec![(
                0,
                self.svg_for_body(
                    r##"  <rect id="shape_000_amodal" x="96" y="144" width="320" height="224" fill="#000000"/>"##,
                ),
            )]
        } else {
            vec![]
        }
    }

    fn manifest(&self) -> FixtureManifest {
        let mut artifacts = manifest_artifacts();
        artifacts.extend(self.input_rasters().into_iter().map(|input| ArtifactRef {
            kind: ArtifactKind::InputRaster,
            path: input.path.to_owned(),
            width: Some(input.width),
            height: Some(input.height),
            sha256: None,
        }));
        artifacts.push(ArtifactRef {
            kind: ArtifactKind::PreviewRaster,
            path: "preview.png".to_owned(),
            width: Some(256),
            height: Some(256),
            sha256: None,
        });

        FixtureManifest {
            schema_version: default_schema_version(),
            fixture_id: self.fixture_id.to_owned(),
            title: self.title.to_owned(),
            family: self.family.to_owned(),
            source_svg: "source.svg".to_owned(),
            inputs: self
                .input_rasters()
                .into_iter()
                .map(|input| RasterInput {
                    path: input.path.to_owned(),
                    width: input.width,
                    height: input.height,
                    background: self.background().map(str::to_owned),
                })
                .collect(),
            ground_truth: "ground_truth.json".to_owned(),
            expected_metrics: "expected_metrics.json".to_owned(),
            artifacts,
            metadata: Metadata::new(),
        }
    }

    fn ground_truth(&self) -> GroundTruth {
        let metadata = if self.is_same_color_overlap_ambiguity() {
            let mut metadata = [
                (
                    "expected_same_color_ambiguity".to_owned(),
                    serde_json::json!(true),
                ),
                (
                    "expected_ambiguity_strategy".to_owned(),
                    serde_json::json!("fallback_visible_union"),
                ),
            ]
            .into_iter()
            .collect::<Metadata>();
            if let Some((candidate_kind, primitive_fit)) =
                self.expected_same_color_split_candidate()
            {
                let evidence =
                    expected_same_color_split_candidate_evidence(candidate_kind, primitive_fit);
                metadata.insert(
                    "expected_same_color_split_candidate".to_owned(),
                    serde_json::json!({
                        "status": "verified_report_only",
                        "candidate_kind": candidate_kind,
                        "primitive_fit": primitive_fit,
                        "export_policy": "visible_union_until_gated",
                        "selected_construction": "visible_union",
                        "visible_alternative": "visible_union_fallback",
                        "report_only_alternative": "same_color_split",
                        "blocked_export_reason": "requires_blocking_render_topology_editability_gates",
                        "required_export_gates": [
                            "render_parity",
                            "topology_parity",
                            "editability_non_regression",
                        ],
                        "decision_rationale": "strong_evidence_candidate_export_deferred_until_blocking_gates",
                        "evidence": evidence,
                    }),
                );
            }
            metadata
        } else if self.primitive_kind == "export_equivalent_abutting_rectangles" {
            [
                (
                    "expected_export_equivalence".to_owned(),
                    serde_json::json!(true),
                ),
                (
                    "expected_export_equivalence_kind".to_owned(),
                    serde_json::json!("abutting_same_color_union"),
                ),
            ]
            .into_iter()
            .collect()
        } else {
            Metadata::new()
        };
        GroundTruth {
            schema_version: default_schema_version(),
            fixture_id: self.fixture_id.to_owned(),
            viewport: Viewport {
                width: 512,
                height: 512,
            },
            palette: self
                .palette
                .iter()
                .map(|color| (*color).to_owned())
                .collect(),
            shapes: self.shape_truths(),
            groups: self.group_truths(),
            topology: TopologyTruth {
                connected_components: self.connected_components,
                holes: self.holes,
            },
            metadata,
        }
    }

    fn expected_metrics(&self) -> ExpectedMetrics {
        let mut gates = vec![
            MetricGate {
                metric: "pixel_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(0.0),
                family: "visual".to_owned(),
                blocking: true,
            },
            MetricGate {
                metric: "edge_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(0.0),
                family: "visual".to_owned(),
                blocking: true,
            },
            MetricGate {
                metric: "local_max_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(0.0),
                family: "visual".to_owned(),
                blocking: true,
            },
            MetricGate {
                metric: "connected_components_actual".to_owned(),
                direction: MetricDirection::Equal,
                value: Some(self.connected_components as f64),
                family: "topology".to_owned(),
                blocking: true,
            },
            MetricGate {
                metric: "holes_actual".to_owned(),
                direction: MetricDirection::Equal,
                value: Some(self.holes as f64),
                family: "topology".to_owned(),
                blocking: true,
            },
        ];
        let has_vectorize_structure_gates =
            !self.is_deferred_material() || self.is_reconstructable_material();
        if has_vectorize_structure_gates {
            gates.extend([
                MetricGate {
                    metric: "node_count".to_owned(),
                    direction: MetricDirection::Max,
                    value: None,
                    family: "editability".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "primitive_recovery".to_owned(),
                    direction: MetricDirection::Min,
                    value: None,
                    family: "structure".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "group_recovery".to_owned(),
                    direction: MetricDirection::Min,
                    value: None,
                    family: "structure".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "stroke_recovery".to_owned(),
                    direction: MetricDirection::Min,
                    value: None,
                    family: "structure".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "cutout_recovery".to_owned(),
                    direction: MetricDirection::Min,
                    value: None,
                    family: "structure".to_owned(),
                    blocking: true,
                },
            ]);
        }
        if !self.is_deferred_material() {
            gates.extend([
                MetricGate {
                    metric: "pixel_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.baseline_vectorize_pixel_gate()),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "edge_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.baseline_vectorize_edge_gate()),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "local_max_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.baseline_vectorize_local_max_gate()),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "path_count".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.baseline_vectorize_path_count_gate()),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "node_count".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.baseline_vectorize_node_count_gate()),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "connected_components_actual".to_owned(),
                    direction: MetricDirection::Equal,
                    value: Some(self.connected_components as f64),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "holes_actual".to_owned(),
                    direction: MetricDirection::Equal,
                    value: Some(self.holes as f64),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
            ]);
        }
        if self.expects_stroke_fallback() {
            gates.push(MetricGate {
                metric: "stroke_fallback_recovery".to_owned(),
                direction: MetricDirection::Min,
                value: None,
                family: "structure".to_owned(),
                blocking: true,
            });
        } else if self.primitive_kind == "centerline_stroke" {
            gates.push(MetricGate {
                metric: "stroke_detail_recovery".to_owned(),
                direction: MetricDirection::Min,
                value: None,
                family: "structure".to_owned(),
                blocking: true,
            });
            gates.push(MetricGate {
                metric: "symmetry_recovery".to_owned(),
                direction: MetricDirection::Min,
                value: None,
                family: "structure".to_owned(),
                blocking: true,
            });
        }
        ExpectedMetrics {
            schema_version: default_schema_version(),
            fixture_id: self.fixture_id.to_owned(),
            gates,
            expected_primitives: self.expected_primitives(),
            metadata: Metadata::new(),
        }
    }

    fn shape_truths(&self) -> Vec<ShapeTruth> {
        if self.primitive_kind == "occlusion_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-rectangle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(128.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(224.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(176.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "occlusion_circle_behind_circle_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-circle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(128.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(320.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(96.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "occlusion_ellipse_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-rectangle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(144.0)),
                        ("ry".to_owned(), serde_json::json!(96.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(224.0)),
                        ("y".to_owned(), serde_json::json!(160.0)),
                        ("width".to_owned(), serde_json::json!(184.0)),
                        ("height".to_owned(), serde_json::json!(192.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "occlusion_circle_behind_ellipse_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-ellipse".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(128.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(320.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(112.0)),
                        ("ry".to_owned(), serde_json::json!(80.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "occlusion_ellipse_behind_circle_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-circle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(144.0)),
                        ("ry".to_owned(), serde_json::json!(96.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(320.0)),
                        ("cy".to_owned(), serde_json::json!(184.0)),
                        ("r".to_owned(), serde_json::json!(80.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "occlusion_ellipse_behind_ellipse_pair" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-ellipse".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(224.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(144.0)),
                        ("ry".to_owned(), serde_json::json!(96.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1f6feb".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(320.0)),
                        ("cy".to_owned(), serde_json::json!(184.0)),
                        ("rx".to_owned(), serde_json::json!(112.0)),
                        ("ry".to_owned(), serde_json::json!(72.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#d73a49".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "icon_wordmark_mark" {
            return self
                .svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, _line)| {
                    let kind = if index == 0 { "circle" } else { "rectangle" };
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: kind.to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "icon_mixed_wordmark_mark" {
            let shape_kinds = [
                "circle",
                "polygon",
                "compound_path",
                "polygon",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "icon_counter_wordmark_mark" {
            let shape_kinds = [
                "ellipse",
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "compound_path",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "icon_multicolor_wordmark_mark" {
            let shape_kinds = [
                "ellipse",
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "rounded_rectangle",
                "rectangle",
                "ellipse",
                "polygon",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "icon_curved_wordmark_mark" {
            let shape_kinds = [
                "circle",
                "rounded_rectangle",
                "compound_path",
                "ellipse",
                "rounded_rectangle",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "lettering_multicolor_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "rounded_rectangle",
                "rectangle",
                "ellipse",
                "polygon",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "lettering_tricolor_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "rectangle",
                "rounded_rectangle",
                "compound_path",
                "ellipse",
                "ellipse",
                "polygon",
                "polygon",
                "polygon",
                "rounded_rectangle",
                "rounded_rectangle",
                "ellipse",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "lettering_slot_counter_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "compound_path",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: (*kind).to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.primitive_kind == "lettering_contrast_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "ellipse",
                "polygon",
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_variable_spacing_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_lobe_bridge_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_shape",
                "polygon",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_rounded_counter_mark"
            || self.primitive_kind == "lettering_polygon_counter_mark"
            || self.primitive_kind == "lettering_star_counter_mark"
            || self.primitive_kind == "lettering_ellipse_counter_mark"
            || self.primitive_kind == "lettering_cross_counter_mark"
            || self.primitive_kind == "lettering_mixed_counter_mark"
        {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_stacked_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "ellipse",
                "polygon",
                "rounded_rectangle",
                "rounded_rectangle",
                "polygon",
                "ellipse",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_accent_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "ellipse",
                "rounded_rectangle",
                "polygon",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_multi_accent_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "ellipse",
                "rounded_rectangle",
                "ellipse",
                "ellipse",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_mixed_accent_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "polygon",
                "ellipse",
                "rounded_rectangle",
                "ellipse",
                "polygon",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_curved_mark" {
            let shape_kinds = [
                "rounded_rectangle",
                "compound_path",
                "ellipse",
                "rounded_rectangle",
                "rounded_rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_mixed_mark" {
            let shape_kinds = [
                "rectangle",
                "compound_path",
                "polygon",
                "rounded_rectangle",
                "ellipse",
                "rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_slanted_mark" {
            let shape_kinds = [
                "rectangle",
                "polygon",
                "polygon",
                "compound_path",
                "rectangle",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "lettering_tapered_mark" {
            let shape_kinds = [
                "polygon",
                "compound_path",
                "polygon",
                "rounded_rectangle",
                "polygon",
            ];
            return shape_kinds
                .iter()
                .enumerate()
                .map(|(index, kind)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: (*kind).to_owned(),
                    expected_strategy: format!("primitive-{kind}"),
                    params: Metadata::new(),
                    fill: self.palette.first().map(|color| (*color).to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "foreground_circle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-circle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(112.0)),
                        ("y".to_owned(), serde_json::json!(136.0)),
                        ("width".to_owned(), serde_json::json!(288.0)),
                        ("height".to_owned(), serde_json::json!(240.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(72.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_rectangle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-rectangle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(280.0)),
                        ("y".to_owned(), serde_json::json!(192.0)),
                        ("width".to_owned(), serde_json::json!(80.0)),
                        ("height".to_owned(), serde_json::json!(96.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_rectangle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-rectangle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(88.0)),
                        ("y".to_owned(), serde_json::json!(136.0)),
                        ("width".to_owned(), serde_json::json!(336.0)),
                        ("height".to_owned(), serde_json::json!(232.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(144.0)),
                        ("y".to_owned(), serde_json::json!(208.0)),
                        ("width".to_owned(), serde_json::json!(128.0)),
                        ("height".to_owned(), serde_json::json!(88.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_ellipse_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-ellipse".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(304.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(80.0)),
                        ("ry".to_owned(), serde_json::json!(56.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_circle_on_ellipse" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-circle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(160.0)),
                        ("ry".to_owned(), serde_json::json!(104.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(288.0)),
                        ("cy".to_owned(), serde_json::json!(248.0)),
                        ("r".to_owned(), serde_json::json!(56.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_ellipse_on_ellipse" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-ellipse".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(160.0)),
                        ("ry".to_owned(), serde_json::json!(104.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(304.0)),
                        ("cy".to_owned(), serde_json::json!(252.0)),
                        ("rx".to_owned(), serde_json::json!(72.0)),
                        ("ry".to_owned(), serde_json::json!(44.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_rectangle_on_ellipse" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-rectangle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(160.0)),
                        ("ry".to_owned(), serde_json::json!(104.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(260.0)),
                        ("y".to_owned(), serde_json::json!(208.0)),
                        ("width".to_owned(), serde_json::json!(88.0)),
                        ("height".to_owned(), serde_json::json!(88.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_triangle_on_ellipse" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-polygon".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(160.0)),
                        ("ry".to_owned(), serde_json::json!(104.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(3)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_polygon_on_ellipse" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "amodal-ellipse-under-polygon".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(160.0)),
                        ("ry".to_owned(), serde_json::json!(104.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        (
                            "point_count".to_owned(),
                            serde_json::json!(self.foreground_polygon_on_ellipse_point_count()),
                        ),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_circle_on_circle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-circle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(144.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(300.0)),
                        ("cy".to_owned(), serde_json::json!(244.0)),
                        ("r".to_owned(), serde_json::json!(52.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_ellipse_on_circle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-ellipse".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(144.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(304.0)),
                        ("cy".to_owned(), serde_json::json!(252.0)),
                        ("rx".to_owned(), serde_json::json!(72.0)),
                        ("ry".to_owned(), serde_json::json!(44.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_rectangle_on_circle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-rectangle".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(144.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle-layer".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(276.0)),
                        ("y".to_owned(), serde_json::json!(210.0)),
                        ("width".to_owned(), serde_json::json!(80.0)),
                        ("height".to_owned(), serde_json::json!(92.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_polygon_on_circle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle-under-polygon".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(144.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        (
                            "point_count".to_owned(),
                            serde_json::json!(self.foreground_polygon_on_circle_point_count()),
                        ),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_ellipse_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-ellipse".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "foreground-ellipse-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(320.0)),
                        ("cy".to_owned(), serde_json::json!(248.0)),
                        ("rx".to_owned(), serde_json::json!(72.0)),
                        ("ry".to_owned(), serde_json::json!(48.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_circle_on_white_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-circle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(112.0)),
                        ("y".to_owned(), serde_json::json!(136.0)),
                        ("width".to_owned(), serde_json::json!(288.0)),
                        ("height".to_owned(), serde_json::json!(240.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#ffffff".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(256.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(72.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_circle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-circle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(136.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(240.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(304.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(72.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_small_circle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-circle".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(88.0)),
                        ("y".to_owned(), serde_json::json!(160.0)),
                        ("width".to_owned(), serde_json::json!(336.0)),
                        ("height".to_owned(), serde_json::json!(192.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "foreground-circle-layer".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(188.0)),
                        ("cy".to_owned(), serde_json::json!(224.0)),
                        ("r".to_owned(), serde_json::json!(48.0)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_triangle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(3)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_diamond_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(4)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_triangle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(3)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_pentagon_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(5)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_hexagon_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(6)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_rotated_rectangle_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(4)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_offset_star_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(10)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_pentagon_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(5)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_hexagon_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(6)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "foreground_star_on_rectangle" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(96.0)),
                        ("y".to_owned(), serde_json::json!(144.0)),
                        ("width".to_owned(), serde_json::json!(320.0)),
                        ("height".to_owned(), serde_json::json!(224.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        ("point_count".to_owned(), serde_json::json!(10)),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.is_foreground_irregular_polygon() {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "amodal-rectangle-under-polygon".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(80.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(352.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        ("layer_index".to_owned(), serde_json::json!(0)),
                        ("z_order".to_owned(), serde_json::json!(0)),
                        ("occluded_by".to_owned(), serde_json::json!(["shape_001"])),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#1d4ed8".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: Some("masks/amodal_shape_000.png".to_owned()),
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "polygon".to_owned(),
                    expected_strategy: "foreground-polygon-layer".to_owned(),
                    params: [
                        (
                            "point_count".to_owned(),
                            serde_json::json!(self.foreground_irregular_polygon_point_count()),
                        ),
                        ("layer_index".to_owned(), serde_json::json!(1)),
                        ("z_order".to_owned(), serde_json::json!(1)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#f97316".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(128.0)),
                        ("y".to_owned(), serde_json::json!(176.0)),
                        ("width".to_owned(), serde_json::json!(256.0)),
                        ("height".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(208.0)),
                        ("y".to_owned(), serde_json::json!(96.0)),
                        ("width".to_owned(), serde_json::json!(96.0)),
                        ("height".to_owned(), serde_json::json!(320.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_offset_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(104.0)),
                        ("y".to_owned(), serde_json::json!(192.0)),
                        ("width".to_owned(), serde_json::json!(272.0)),
                        ("height".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(248.0)),
                        ("y".to_owned(), serde_json::json!(112.0)),
                        ("width".to_owned(), serde_json::json!(96.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_three_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(104.0)),
                        ("y".to_owned(), serde_json::json!(208.0)),
                        ("width".to_owned(), serde_json::json!(304.0)),
                        ("height".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(152.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(80.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_002".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(304.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(80.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_002.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_circle_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(162.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(350.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("r".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_t_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(104.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(304.0)),
                        ("height".to_owned(), serde_json::json!(96.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("x".to_owned(), serde_json::json!(208.0)),
                        ("y".to_owned(), serde_json::json!(128.0)),
                        ("width".to_owned(), serde_json::json!(96.0)),
                        ("height".to_owned(), serde_json::json!(256.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_ellipse_overlap_ambiguity" {
            return vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(176.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(104.0)),
                        ("ry".to_owned(), serde_json::json!(80.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "ellipse".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [
                        ("cx".to_owned(), serde_json::json!(336.0)),
                        ("cy".to_owned(), serde_json::json!(256.0)),
                        ("rx".to_owned(), serde_json::json!(104.0)),
                        ("ry".to_owned(), serde_json::json!(80.0)),
                        (
                            "ambiguity_kind".to_owned(),
                            serde_json::json!("same_color_overlap"),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some("masks/visible_shape_001.png".to_owned()),
                    amodal_mask: None,
                },
            ];
        }

        if self.primitive_kind == "same_color_polygon_overlap_ambiguity" {
            return self
                .svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, _line)| ShapeTruth {
                    shape_id: format!("shape_{index:03}"),
                    kind: "polygon".to_owned(),
                    expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                    params: [(
                        "ambiguity_kind".to_owned(),
                        serde_json::json!("same_color_overlap"),
                    )]
                    .into_iter()
                    .collect(),
                    fill: Some("#0969da".to_owned()),
                    stroke: None,
                    visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                    amodal_mask: None,
                })
                .collect();
        }

        if self.primitive_kind == "export_equivalent_abutting_rectangles" {
            return vec![ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "rectangle".to_owned(),
                expected_strategy: "visible-union-export-equivalent".to_owned(),
                params: [
                    ("x".to_owned(), serde_json::json!(128.0)),
                    ("y".to_owned(), serde_json::json!(192.0)),
                    ("width".to_owned(), serde_json::json!(256.0)),
                    ("height".to_owned(), serde_json::json!(128.0)),
                    (
                        "source_shape_count".to_owned(),
                        serde_json::json!(self.source_shape_count()),
                    ),
                    (
                        "export_equivalence_kind".to_owned(),
                        serde_json::json!("abutting_same_color_union"),
                    ),
                    (
                        "rejected_alternative".to_owned(),
                        serde_json::json!("source_rect_split_without_visible_boundary"),
                    ),
                ]
                .into_iter()
                .collect(),
                fill: Some("#0969da".to_owned()),
                stroke: None,
                visible_mask: Some("masks/visible_shape_000.png".to_owned()),
                amodal_mask: None,
            }];
        }

        if self.primitive_kind == "lettering_counter_mark" {
            return self
                .svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, _line)| {
                    let kind = if index == 0 {
                        "compound_path"
                    } else {
                        "rectangle"
                    };
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    let params = if index == 0 {
                        [
                            ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                            ("cutout_kind".to_owned(), serde_json::json!("circle")),
                            ("cutout_count".to_owned(), serde_json::json!(1)),
                        ]
                        .into_iter()
                        .collect()
                    } else {
                        Metadata::new()
                    };
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: kind.to_owned(),
                        expected_strategy: format!("primitive-{kind}"),
                        params,
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        if self.is_deferred_material() {
            let material_kind = match self.primitive_kind {
                "deferred_raster_island_material" => "raster_unsuitable",
                "deferred_shadow_material" => "shadow",
                "deferred_transparency_material" => "transparency",
                _ => "gradient",
            };
            if self.is_reconstructable_gradient_foreground_material() {
                let foreground_fills = self.gradient_foreground_fills();
                let mut truths = vec![ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "gradient_material".to_owned(),
                    expected_strategy: "reconstruct_material-gradient".to_owned(),
                    params: [
                        ("material_kind".to_owned(), serde_json::json!("gradient")),
                        (
                            "strategy".to_owned(),
                            serde_json::json!("reconstruct_material"),
                        ),
                        ("z_order".to_owned(), serde_json::json!(0)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: None,
                    stroke: None,
                    visible_mask: None,
                    amodal_mask: None,
                }];
                truths.extend(
                    self.gradient_foreground_shape_kinds()
                        .iter()
                        .zip(foreground_fills.iter())
                        .enumerate()
                        .map(|(index, (foreground_kind, foreground_fill))| ShapeTruth {
                            shape_id: format!("shape_{:03}", index + 1),
                            kind: (*foreground_kind).to_owned(),
                            expected_strategy: gradient_foreground_expected_strategy(
                                foreground_kind,
                            )
                            .to_owned(),
                            params: [("z_order".to_owned(), serde_json::json!(index + 1))]
                                .into_iter()
                                .collect(),
                            fill: Some((*foreground_fill).to_owned()),
                            stroke: None,
                            visible_mask: None,
                            amodal_mask: None,
                        }),
                );
                return truths;
            }
            if self.is_reconstructable_shadow_material() {
                return vec![
                    ShapeTruth {
                        shape_id: "shape_000".to_owned(),
                        kind: "shadow_material".to_owned(),
                        expected_strategy: "reconstruct_material-shadow".to_owned(),
                        params: [
                            ("material_kind".to_owned(), serde_json::json!("shadow")),
                            (
                                "strategy".to_owned(),
                                serde_json::json!("reconstruct_material"),
                            ),
                            ("z_order".to_owned(), serde_json::json!(0)),
                        ]
                        .into_iter()
                        .collect(),
                        fill: None,
                        stroke: None,
                        visible_mask: None,
                        amodal_mask: None,
                    },
                    ShapeTruth {
                        shape_id: "shape_001".to_owned(),
                        kind: "rounded_rectangle".to_owned(),
                        expected_strategy: "foreground-rounded-rectangle-layer".to_owned(),
                        params: [("z_order".to_owned(), serde_json::json!(1))]
                            .into_iter()
                            .collect(),
                        fill: None,
                        stroke: None,
                        visible_mask: None,
                        amodal_mask: None,
                    },
                ];
            }
            let strategy = if self.is_reconstructable_material() {
                "reconstruct_material"
            } else if self.primitive_kind == "deferred_raster_island_material" {
                "raster_fallback"
            } else {
                "defer_material"
            };
            return vec![ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: self.material_shape_kind().to_owned(),
                expected_strategy: format!("{strategy}-{material_kind}"),
                params: [
                    ("material_kind".to_owned(), serde_json::json!(material_kind)),
                    ("strategy".to_owned(), serde_json::json!(strategy)),
                ]
                .into_iter()
                .collect(),
                fill: None,
                stroke: None,
                visible_mask: None,
                amodal_mask: None,
            }];
        }

        if self.is_multi_shape() {
            return self
                .svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, _line)| {
                    let color = self
                        .palette
                        .get(index)
                        .or_else(|| self.palette.last())
                        .copied()
                        .unwrap_or("#000000");
                    ShapeTruth {
                        shape_id: format!("shape_{index:03}"),
                        kind: self.multi_shape_kind().to_owned(),
                        expected_strategy: format!("primitive-{}", self.multi_shape_kind()),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        let params = if self.primitive_kind == "centerline_stroke" {
            self.stroke_truth_params()
        } else if self.fixture_id == "layer-cutout-circle-in-square" {
            [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(112.0)),
                ("y".to_owned(), serde_json::json!(112.0)),
                ("width".to_owned(), serde_json::json!(288.0)),
                ("height".to_owned(), serde_json::json!(288.0)),
                ("cutout_kind".to_owned(), serde_json::json!("circle")),
                ("cutout_cx".to_owned(), serde_json::json!(256.0)),
                ("cutout_cy".to_owned(), serde_json::json!(256.0)),
                ("cutout_r".to_owned(), serde_json::json!(72.0)),
            ]
            .into_iter()
            .collect()
        } else if self.fixture_id == "layer-cutout-ellipse-in-rectangle" {
            [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(128.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(256.0)),
                ("cutout_kind".to_owned(), serde_json::json!("ellipse")),
                ("cutout_cx".to_owned(), serde_json::json!(256.0)),
                ("cutout_cy".to_owned(), serde_json::json!(256.0)),
                ("cutout_rx".to_owned(), serde_json::json!(96.0)),
                ("cutout_ry".to_owned(), serde_json::json!(64.0)),
            ]
            .into_iter()
            .collect()
        } else if self.fixture_id == "layer-cutout-rectangle-in-rectangle" {
            [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(128.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(256.0)),
                ("cutout_kind".to_owned(), serde_json::json!("rectangle")),
                ("cutout_x".to_owned(), serde_json::json!(184.0)),
                ("cutout_y".to_owned(), serde_json::json!(200.0)),
                ("cutout_width".to_owned(), serde_json::json!(144.0)),
                ("cutout_height".to_owned(), serde_json::json!(96.0)),
            ]
            .into_iter()
            .collect()
        } else if self.fixture_id == "layer-cutout-rounded-rectangle-in-rectangle" {
            [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(128.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(256.0)),
                (
                    "cutout_kind".to_owned(),
                    serde_json::json!("rounded_rectangle"),
                ),
                ("cutout_x".to_owned(), serde_json::json!(176.0)),
                ("cutout_y".to_owned(), serde_json::json!(200.0)),
                ("cutout_width".to_owned(), serde_json::json!(160.0)),
                ("cutout_height".to_owned(), serde_json::json!(96.0)),
                ("cutout_rx".to_owned(), serde_json::json!(32.0)),
                ("cutout_ry".to_owned(), serde_json::json!(32.0)),
            ]
            .into_iter()
            .collect()
        } else if self.fixture_id == "layer-cutout-line-in-rectangle" {
            [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(128.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(256.0)),
                ("cutout_kind".to_owned(), serde_json::json!("line")),
                ("cutout_x".to_owned(), serde_json::json!(160.0)),
                ("cutout_y".to_owned(), serde_json::json!(240.0)),
                ("cutout_width".to_owned(), serde_json::json!(192.0)),
                ("cutout_height".to_owned(), serde_json::json!(32.0)),
                (
                    "cutout_orientation".to_owned(),
                    serde_json::json!("horizontal"),
                ),
            ]
            .into_iter()
            .collect()
        } else if self.fixture_id == "layer-cutout-cross-in-rectangle" {
            let mut params: Metadata = [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(112.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(288.0)),
                ("cutout_kind".to_owned(), serde_json::json!("cross")),
                ("cutout_x".to_owned(), serde_json::json!(176.0)),
                ("cutout_y".to_owned(), serde_json::json!(176.0)),
                ("cutout_width".to_owned(), serde_json::json!(160.0)),
                ("cutout_height".to_owned(), serde_json::json!(160.0)),
            ]
            .into_iter()
            .collect();
            params.insert(
                "cutout_points".to_owned(),
                serde_json::json!([
                    [232.0, 176.0],
                    [280.0, 176.0],
                    [280.0, 232.0],
                    [336.0, 232.0],
                    [336.0, 280.0],
                    [280.0, 280.0],
                    [280.0, 336.0],
                    [232.0, 336.0],
                    [232.0, 280.0],
                    [176.0, 280.0],
                    [176.0, 232.0],
                    [232.0, 232.0]
                ]),
            );
            params
        } else if self.fixture_id == "layer-cutout-double-rectangles-in-rectangle" {
            let mut params: Metadata = [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(112.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(288.0)),
                ("cutout_kind".to_owned(), serde_json::json!("rectangle")),
                ("cutout_count".to_owned(), serde_json::json!(2)),
            ]
            .into_iter()
            .collect();
            params.insert(
                "cutouts".to_owned(),
                serde_json::json!([
                    {
                        "x": 184.0,
                        "y": 176.0,
                        "width": 144.0,
                        "height": 48.0
                    },
                    {
                        "x": 184.0,
                        "y": 288.0,
                        "width": 144.0,
                        "height": 48.0
                    }
                ]),
            );
            params
        } else if self.fixture_id == "layer-cutout-ellipse-and-rectangle-in-rectangle" {
            let mut params: Metadata = [
                ("outer_kind".to_owned(), serde_json::json!("rectangle")),
                ("x".to_owned(), serde_json::json!(96.0)),
                ("y".to_owned(), serde_json::json!(112.0)),
                ("width".to_owned(), serde_json::json!(320.0)),
                ("height".to_owned(), serde_json::json!(288.0)),
                ("cutout_kind".to_owned(), serde_json::json!("mixed")),
                ("cutout_count".to_owned(), serde_json::json!(2)),
            ]
            .into_iter()
            .collect();
            params.insert(
                "cutouts".to_owned(),
                serde_json::json!([
                    {
                        "kind": "ellipse",
                        "cx": 256.0,
                        "cy": 192.0,
                        "rx": 88.0,
                        "ry": 48.0
                    },
                    {
                        "kind": "rectangle",
                        "x": 184.0,
                        "y": 288.0,
                        "width": 144.0,
                        "height": 48.0
                    }
                ]),
            );
            params
        } else {
            Metadata::new()
        };
        let expected_strategy = if self.primitive_kind == "compound_path" {
            "region-graph-compound-path".to_owned()
        } else {
            format!("primitive-{}", self.primitive_kind)
        };

        vec![ShapeTruth {
            shape_id: "shape_000".to_owned(),
            kind: self.primitive_kind.to_owned(),
            expected_strategy,
            params,
            fill: self.fill.map(|color| color.to_owned()),
            stroke: self.stroke.map(|color| color.to_owned()),
            visible_mask: Some("masks/visible_shape_000.png".to_owned()),
            amodal_mask: None,
        }]
    }

    fn stroke_truth_params(&self) -> Metadata {
        let centerline_path = self.stroke_centerline_path();
        let centerline_points = centerline_path.points;
        let centerline_kind = centerline_path.kind;
        let point_count = centerline_points.len() as u32;
        let linecap = self.svg_attribute("stroke-linecap").unwrap_or("butt");
        let stroke_width = self
            .svg_attribute("stroke-width")
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or_else(|| {
                panic!(
                    "stroke fixture {} must declare stroke-width",
                    self.fixture_id
                )
            });

        let mut params = [
            (
                "centerline_kind".to_owned(),
                serde_json::json!(centerline_kind),
            ),
            (
                "centerline_points".to_owned(),
                serde_json::json!(centerline_points),
            ),
            ("linecap".to_owned(), serde_json::json!(linecap)),
            ("point_count".to_owned(), serde_json::json!(point_count)),
            ("stroke_width".to_owned(), serde_json::json!(stroke_width)),
        ]
        .into_iter()
        .collect::<Metadata>();
        if let Some(linejoin) = self.svg_attribute("stroke-linejoin") {
            params.insert("linejoin".to_owned(), serde_json::json!(linejoin));
        }
        if self.expects_stroke_fallback() {
            params.insert(
                "expected_stroke_fallback".to_owned(),
                serde_json::json!(true),
            );
            params.insert(
                "stroke_fallback_kind".to_owned(),
                serde_json::json!("filled_contour"),
            );
            params.insert(
                "stroke_fallback_reason".to_owned(),
                serde_json::json!("unsupported_centerline_template"),
            );
        }
        if let Some(symmetry) = reflection_symmetry(&centerline_points) {
            params.insert("symmetry_candidate".to_owned(), serde_json::json!(true));
            params.insert("symmetry_kind".to_owned(), serde_json::json!(symmetry.kind));
            if let Some(axis_x) = symmetry.axis_x {
                params.insert("symmetry_axis_x".to_owned(), serde_json::json!(axis_x));
            }
            if let Some(axis_y) = symmetry.axis_y {
                params.insert("symmetry_axis_y".to_owned(), serde_json::json!(axis_y));
            }
            params.insert(
                "symmetry_point_pairs".to_owned(),
                serde_json::json!(symmetry.point_pairs),
            );
        }
        params
    }

    fn stroke_centerline_path(&self) -> StrokeCenterlinePath {
        self.svg_attribute("d")
            .and_then(parse_path_centerline)
            .unwrap_or_else(|| {
                panic!(
                    "stroke fixture {} must use an M/L path or simple semicircle A path",
                    self.fixture_id
                )
            })
    }

    fn svg_attribute(&self, name: &str) -> Option<&str> {
        let needle = format!(r#" {name}=""#);
        let start = self.svg_body.find(&needle)? + needle.len();
        let end = self.svg_body[start..].find('"')? + start;
        Some(&self.svg_body[start..end])
    }

    fn expects_stroke_fallback(&self) -> bool {
        self.fixture_id == "stroke-polyline-freeform-round-join-fallback"
    }

    fn expected_primitives(&self) -> Vec<String> {
        if self.expects_stroke_fallback() {
            Vec::new()
        } else if self.primitive_kind == "occlusion_pair" {
            vec!["circle".to_owned(), "rectangle".to_owned()]
        } else if self.primitive_kind == "occlusion_circle_behind_circle_pair" {
            vec!["circle".to_owned(), "circle".to_owned()]
        } else if self.primitive_kind == "occlusion_ellipse_pair" {
            vec!["ellipse".to_owned(), "rectangle".to_owned()]
        } else if self.primitive_kind == "occlusion_circle_behind_ellipse_pair" {
            vec!["circle".to_owned(), "ellipse".to_owned()]
        } else if self.primitive_kind == "occlusion_ellipse_behind_circle_pair" {
            vec!["ellipse".to_owned(), "circle".to_owned()]
        } else if self.primitive_kind == "occlusion_ellipse_behind_ellipse_pair" {
            vec!["ellipse".to_owned(), "ellipse".to_owned()]
        } else if self.primitive_kind == "foreground_circle_on_rectangle"
            || self.primitive_kind == "foreground_circle_on_white_rectangle"
            || self.primitive_kind == "foreground_offset_circle_on_rectangle"
            || self.primitive_kind == "foreground_small_circle_on_rectangle"
        {
            vec!["rectangle".to_owned(), "circle".to_owned()]
        } else if self.primitive_kind == "foreground_circle_on_ellipse" {
            vec!["ellipse".to_owned(), "circle".to_owned()]
        } else if self.primitive_kind == "foreground_ellipse_on_ellipse" {
            vec!["ellipse".to_owned(), "ellipse".to_owned()]
        } else if self.primitive_kind == "foreground_circle_on_circle" {
            vec!["circle".to_owned(), "circle".to_owned()]
        } else if self.primitive_kind == "foreground_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_rectangle_on_rectangle"
        {
            vec!["rectangle".to_owned(), "rectangle".to_owned()]
        } else if self.primitive_kind == "foreground_rectangle_on_ellipse" {
            vec!["ellipse".to_owned(), "rectangle".to_owned()]
        } else if self.primitive_kind == "foreground_triangle_on_ellipse"
            || self.primitive_kind == "foreground_polygon_on_ellipse"
        {
            vec!["ellipse".to_owned(), "polygon".to_owned()]
        } else if self.primitive_kind == "foreground_rectangle_on_circle" {
            vec!["circle".to_owned(), "rectangle".to_owned()]
        } else if self.primitive_kind == "foreground_polygon_on_circle" {
            vec!["circle".to_owned(), "polygon".to_owned()]
        } else if self.primitive_kind == "foreground_ellipse_on_rectangle"
            || self.primitive_kind == "foreground_offset_ellipse_on_rectangle"
        {
            vec!["rectangle".to_owned(), "ellipse".to_owned()]
        } else if self.primitive_kind == "foreground_ellipse_on_circle" {
            vec!["circle".to_owned(), "ellipse".to_owned()]
        } else if self.primitive_kind == "foreground_triangle_on_rectangle"
            || self.primitive_kind == "foreground_diamond_on_rectangle"
            || self.primitive_kind == "foreground_offset_triangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_offset_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_rotated_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_star_on_rectangle"
            || self.primitive_kind == "foreground_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_star_on_rectangle"
            || self.is_foreground_irregular_polygon()
        {
            vec!["rectangle".to_owned(), "polygon".to_owned()]
        } else if self.is_same_color_overlap_ambiguity() {
            vec![]
        } else if self.primitive_kind == "export_equivalent_abutting_rectangles" {
            vec!["rectangle".to_owned()]
        } else if self.primitive_kind == "icon_wordmark_mark" {
            let mut primitives = vec!["circle".to_owned()];
            primitives.extend((1..self.shape_count()).map(|_| "rectangle".to_owned()));
            primitives
        } else if self.primitive_kind == "icon_mixed_wordmark_mark" {
            vec![
                "circle".to_owned(),
                "polygon".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "icon_counter_wordmark_mark" {
            vec![
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "icon_multicolor_wordmark_mark" {
            vec![
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "rectangle".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "icon_curved_wordmark_mark" {
            vec![
                "circle".to_owned(),
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_multicolor_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "rectangle".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_tricolor_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "rectangle".to_owned(),
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
                "polygon".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "rounded_rectangle".to_owned(),
                "ellipse".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_slot_counter_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_contrast_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_variable_spacing_mark"
            || self.primitive_kind == "lettering_rounded_counter_mark"
            || self.primitive_kind == "lettering_polygon_counter_mark"
            || self.primitive_kind == "lettering_star_counter_mark"
            || self.primitive_kind == "lettering_ellipse_counter_mark"
            || self.primitive_kind == "lettering_cross_counter_mark"
            || self.primitive_kind == "lettering_mixed_counter_mark"
            || self.primitive_kind == "lettering_lobe_bridge_mark"
        {
            vec![
                "rounded_rectangle".to_owned(),
                if self.primitive_kind == "lettering_lobe_bridge_mark" {
                    "compound_shape".to_owned()
                } else {
                    "compound_path".to_owned()
                },
                "polygon".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_stacked_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "rounded_rectangle".to_owned(),
                "polygon".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_accent_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "polygon".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_multi_accent_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "ellipse".to_owned(),
                "ellipse".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_mixed_accent_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "ellipse".to_owned(),
                "polygon".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_counter_mark" {
            let mut primitives = vec!["compound_path".to_owned()];
            primitives.extend((1..self.shape_count()).map(|_| "rectangle".to_owned()));
            primitives
        } else if self.primitive_kind == "lettering_curved_mark" {
            vec![
                "rounded_rectangle".to_owned(),
                "compound_path".to_owned(),
                "ellipse".to_owned(),
                "rounded_rectangle".to_owned(),
                "rounded_rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_mixed_mark" {
            vec![
                "rectangle".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "ellipse".to_owned(),
                "rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_slanted_mark" {
            vec![
                "rectangle".to_owned(),
                "polygon".to_owned(),
                "polygon".to_owned(),
                "compound_path".to_owned(),
                "rectangle".to_owned(),
            ]
        } else if self.primitive_kind == "lettering_tapered_mark" {
            vec![
                "polygon".to_owned(),
                "compound_path".to_owned(),
                "polygon".to_owned(),
                "rounded_rectangle".to_owned(),
                "polygon".to_owned(),
            ]
        } else if self.is_reconstructable_material() {
            if self.is_reconstructable_gradient_foreground_material() {
                let mut primitives = vec!["gradient_material".to_owned()];
                primitives.extend(
                    self.gradient_foreground_shape_kinds()
                        .iter()
                        .map(|kind| (*kind).to_owned()),
                );
                primitives
            } else if self.is_reconstructable_shadow_material() {
                vec!["shadow_material".to_owned(), "rounded_rectangle".to_owned()]
            } else {
                vec![self.material_shape_kind().to_owned()]
            }
        } else if self.is_deferred_material() {
            vec![]
        } else if self.is_multi_shape() {
            vec![self.multi_shape_kind().to_owned(); self.shape_count()]
        } else {
            vec![self.primitive_kind.to_owned()]
        }
    }

    fn group_truths(&self) -> Vec<GroupTruth> {
        if self.family == "synthetic-logo" {
            return self.synthetic_logo_group_truths();
        }
        if self.primitive_kind == "icon_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..self.shape_count())
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: Metadata::new(),
                },
            ];
        }
        if self.primitive_kind == "lettering_like_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: Metadata::new(),
            }];
        }
        if self.primitive_kind == "lettering_counter_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: Metadata::new(),
            }];
        }
        if self.primitive_kind == "same_color_nonuniform_repetition"
            || self.primitive_kind == "same_color_nonuniform_ellipse_repetition"
            || self.primitive_kind == "same_color_nonuniform_polygon_repetition"
        {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "same_color_repetition".to_owned(),
                metadata: [(
                    "expected_instance_candidate".to_owned(),
                    serde_json::json!(false),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.is_multi_shape() && self.shape_count() > 1 && self.unique_palette_count() == 1 {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "same_color_repetition".to_owned(),
                metadata: Metadata::new(),
            }];
        }
        vec![]
    }

    fn synthetic_logo_group_truths(&self) -> Vec<GroupTruth> {
        if self.primitive_kind == "icon_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..self.shape_count())
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("segmented_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "icon_mixed_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..self.shape_count())
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "icon_counter_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..self.shape_count())
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "icon_multicolor_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..5).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
                GroupTruth {
                    group_id: "group_002".to_owned(),
                    children: (5..9).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "icon_curved_wordmark_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "icon_group".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (1..self.shape_count())
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("curved_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "lettering_like_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("segmented_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_curved_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("curved_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_mixed_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_multicolor_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: (0..4).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (4..8).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "lettering_tricolor_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: [0, 3, 6, 9]
                        .into_iter()
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [
                        (
                            "expected_lettering_group_kind".to_owned(),
                            serde_json::json!("mixed_component_logotype"),
                        ),
                        (
                            "expected_nonuniform_spacing".to_owned(),
                            serde_json::json!(true),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: [1, 4, 7, 10]
                        .into_iter()
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [
                        (
                            "expected_lettering_group_kind".to_owned(),
                            serde_json::json!("mixed_component_logotype"),
                        ),
                        (
                            "expected_nonuniform_spacing".to_owned(),
                            serde_json::json!(true),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                },
                GroupTruth {
                    group_id: "group_002".to_owned(),
                    children: [2, 5, 8, 11]
                        .into_iter()
                        .map(|index| format!("shape_{index:03}"))
                        .collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [
                        (
                            "expected_lettering_group_kind".to_owned(),
                            serde_json::json!("mixed_component_logotype"),
                        ),
                        (
                            "expected_nonuniform_spacing".to_owned(),
                            serde_json::json!(true),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "lettering_contrast_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_variable_spacing_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [
                    (
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    ),
                    (
                        "expected_nonuniform_spacing".to_owned(),
                        serde_json::json!(true),
                    ),
                ]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_lobe_bridge_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [
                    (
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    ),
                    (
                        "expected_stroke_contrast_component_count".to_owned(),
                        serde_json::json!(1),
                    ),
                    (
                        "expected_lobe_bridge_component_count".to_owned(),
                        serde_json::json!(1),
                    ),
                    (
                        "expected_nonuniform_spacing".to_owned(),
                        serde_json::json!(true),
                    ),
                ]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_rounded_counter_mark"
            || self.primitive_kind == "lettering_polygon_counter_mark"
            || self.primitive_kind == "lettering_star_counter_mark"
            || self.primitive_kind == "lettering_ellipse_counter_mark"
            || self.primitive_kind == "lettering_cross_counter_mark"
            || self.primitive_kind == "lettering_mixed_counter_mark"
        {
            let mut metadata = [
                (
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                (
                    "expected_nonuniform_spacing".to_owned(),
                    serde_json::json!(true),
                ),
            ]
            .into_iter()
            .collect::<Metadata>();
            if self.primitive_kind == "lettering_ellipse_counter_mark" {
                metadata.insert(
                    "expected_ellipse_counter_count".to_owned(),
                    serde_json::json!(1),
                );
            }
            if self.primitive_kind == "lettering_mixed_counter_mark" {
                metadata.insert(
                    "expected_mixed_counter_count".to_owned(),
                    serde_json::json!(1),
                );
            }
            if self.primitive_kind == "lettering_cross_counter_mark" {
                metadata.insert(
                    "expected_cross_counter_count".to_owned(),
                    serde_json::json!(1),
                );
            }
            if self.primitive_kind == "lettering_star_counter_mark" {
                metadata.insert(
                    "expected_polygon_counter_count".to_owned(),
                    serde_json::json!(1),
                );
                metadata.insert(
                    "expected_star_counter_count".to_owned(),
                    serde_json::json!(1),
                );
            }
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata,
            }];
        }
        if self.primitive_kind == "lettering_slot_counter_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [
                    (
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    ),
                    (
                        "expected_nonuniform_spacing".to_owned(),
                        serde_json::json!(true),
                    ),
                ]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_stacked_mark" {
            return vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: (0..4).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
                GroupTruth {
                    group_id: "group_001".to_owned(),
                    children: (4..8).map(|index| format!("shape_{index:03}")).collect(),
                    kind: "lettering_like_group".to_owned(),
                    metadata: [(
                        "expected_lettering_group_kind".to_owned(),
                        serde_json::json!("mixed_component_logotype"),
                    )]
                    .into_iter()
                    .collect(),
                },
            ];
        }
        if self.primitive_kind == "lettering_accent_mark"
            || self.primitive_kind == "lettering_multi_accent_mark"
            || self.primitive_kind == "lettering_mixed_accent_mark"
        {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_slanted_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        if self.primitive_kind == "lettering_tapered_mark" {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "lettering_like_group".to_owned(),
                metadata: [(
                    "expected_lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                )]
                .into_iter()
                .collect(),
            }];
        }
        vec![]
    }

    fn shape_count(&self) -> usize {
        if self.is_multi_shape() {
            self.svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
        } else {
            1
        }
    }

    fn source_shape_count(&self) -> usize {
        self.svg_body
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
    }

    fn unique_palette_count(&self) -> usize {
        let mut colors = self.palette.to_vec();
        colors.sort_unstable();
        colors.dedup();
        colors.len()
    }

    fn is_multi_shape(&self) -> bool {
        matches!(
            self.primitive_kind,
            "multi_shape_mark"
                | "same_color_nonuniform_repetition"
                | "same_color_nonuniform_ellipse_repetition"
                | "same_color_nonuniform_polygon_repetition"
                | "multi_shape_circle_mark"
                | "multi_shape_ellipse_mark"
                | "multi_shape_polygon_mark"
                | "lettering_like_mark"
                | "lettering_counter_mark"
                | "lettering_curved_mark"
                | "lettering_mixed_mark"
                | "lettering_multicolor_mark"
                | "lettering_tricolor_mark"
                | "lettering_contrast_mark"
                | "lettering_variable_spacing_mark"
                | "lettering_rounded_counter_mark"
                | "lettering_polygon_counter_mark"
                | "lettering_star_counter_mark"
                | "lettering_ellipse_counter_mark"
                | "lettering_cross_counter_mark"
                | "lettering_mixed_counter_mark"
                | "lettering_lobe_bridge_mark"
                | "lettering_slot_counter_mark"
                | "lettering_stacked_mark"
                | "lettering_accent_mark"
                | "lettering_multi_accent_mark"
                | "lettering_mixed_accent_mark"
                | "lettering_slanted_mark"
                | "lettering_tapered_mark"
                | "icon_wordmark_mark"
                | "icon_mixed_wordmark_mark"
                | "icon_counter_wordmark_mark"
                | "icon_multicolor_wordmark_mark"
                | "icon_curved_wordmark_mark"
        )
    }

    fn is_deferred_material(&self) -> bool {
        matches!(
            self.primitive_kind,
            "deferred_gradient_material"
                | "deferred_gradient_foreground_rectangle_material"
                | "deferred_gradient_foreground_circle_material"
                | "deferred_gradient_foreground_ellipse_material"
                | "deferred_gradient_foreground_two_circles_material"
                | "deferred_gradient_foreground_colored_circle_material"
                | "deferred_raster_island_material"
                | "deferred_shadow_material"
                | "deferred_transparency_material"
        )
    }

    fn is_reconstructable_gradient_material(&self) -> bool {
        self.primitive_kind == "deferred_gradient_material"
            || self.is_reconstructable_gradient_foreground_material()
    }

    fn is_reconstructable_gradient_foreground_material(&self) -> bool {
        !self.gradient_foreground_shape_kinds().is_empty()
    }

    fn gradient_foreground_shape_kinds(&self) -> &'static [&'static str] {
        match self.primitive_kind {
            "deferred_gradient_foreground_rectangle_material" => &["rectangle"],
            "deferred_gradient_foreground_circle_material" => &["circle"],
            "deferred_gradient_foreground_ellipse_material" => &["ellipse"],
            "deferred_gradient_foreground_two_circles_material" => &["circle", "circle"],
            "deferred_gradient_foreground_colored_circle_material" => &["circle"],
            _ => &[],
        }
    }

    fn gradient_foreground_fills(&self) -> &'static [&'static str] {
        match self.primitive_kind {
            "deferred_gradient_foreground_colored_circle_material" => &["#f59e0b"],
            "deferred_gradient_foreground_two_circles_material" => &["#ffffff", "#ffffff"],
            "deferred_gradient_foreground_rectangle_material"
            | "deferred_gradient_foreground_circle_material"
            | "deferred_gradient_foreground_ellipse_material" => &["#ffffff"],
            _ => &[],
        }
    }

    fn is_reconstructable_transparency_material(&self) -> bool {
        self.primitive_kind == "deferred_transparency_material"
    }

    fn is_reconstructable_shadow_material(&self) -> bool {
        self.primitive_kind == "deferred_shadow_material"
    }

    fn is_reconstructable_material(&self) -> bool {
        self.is_reconstructable_gradient_material()
            || self.is_reconstructable_transparency_material()
            || self.is_reconstructable_shadow_material()
    }

    fn material_shape_kind(&self) -> &'static str {
        if self.is_reconstructable_gradient_material() {
            "gradient_material"
        } else if self.is_reconstructable_transparency_material() {
            "transparency_material"
        } else {
            "deferred_material"
        }
    }

    fn is_same_color_overlap_ambiguity(&self) -> bool {
        matches!(
            self.primitive_kind,
            "same_color_overlap_ambiguity"
                | "same_color_offset_overlap_ambiguity"
                | "same_color_three_overlap_ambiguity"
                | "same_color_circle_overlap_ambiguity"
                | "same_color_t_overlap_ambiguity"
                | "same_color_ellipse_overlap_ambiguity"
                | "same_color_polygon_overlap_ambiguity"
        )
    }

    fn is_foreground_irregular_polygon(&self) -> bool {
        self.primitive_kind == "foreground_irregular_polygon_on_rectangle"
    }

    fn foreground_irregular_polygon_points(&self) -> Option<&'static str> {
        match self.fixture_id {
            "layer-foreground-scalene-triangle-on-rectangle" => Some("184,336 292,168 376,336"),
            "layer-foreground-skew-quadrilateral-on-rectangle" => {
                Some("168,192 352,168 384,296 224,336")
            }
            "layer-foreground-irregular-pentagon-on-rectangle" => {
                Some("232,168 368,216 344,344 212,328 152,232")
            }
            "layer-foreground-left-scalene-triangle-on-rectangle" => {
                Some("136,184 272,216 192,344")
            }
            "layer-foreground-trapezoid-on-rectangle" => Some("168,184 352,184 392,328 216,336"),
            "layer-foreground-irregular-wide-pentagon-on-rectangle" => {
                Some("168,216 296,176 384,232 344,312 200,320")
            }
            "layer-foreground-right-scalene-triangle-on-rectangle" => {
                Some("280,176 392,216 336,344")
            }
            "layer-foreground-narrow-quadrilateral-on-rectangle" => {
                Some("232,160 336,192 312,352 192,304")
            }
            "layer-foreground-notched-pentagon-on-rectangle" => {
                Some("280,168 360,232 300,328 168,344 144,216")
            }
            _ => None,
        }
    }

    fn foreground_irregular_polygon_point_count(&self) -> usize {
        self.foreground_irregular_polygon_points()
            .map(|points| points.split_whitespace().count())
            .unwrap_or(0)
    }

    fn foreground_polygon_on_ellipse_points(&self) -> Option<&'static str> {
        match self.fixture_id {
            "layer-foreground-pentagon-on-ellipse" => {
                Some("256,168 332,226 303,324 209,324 180,226")
            }
            "layer-foreground-star-on-ellipse" => Some(
                "256,168 283,231 352,232 298,275 316,344 256,307 196,344 214,275 160,232 229,231",
            ),
            _ => None,
        }
    }

    fn foreground_polygon_on_ellipse_point_count(&self) -> usize {
        self.foreground_polygon_on_ellipse_points()
            .map(|points| points.split_whitespace().count())
            .unwrap_or(0)
    }

    fn foreground_polygon_on_circle_points(&self) -> Option<&'static str> {
        match self.fixture_id {
            "layer-foreground-triangle-on-circle" => Some("256,144 336,336 176,336"),
            "layer-foreground-pentagon-on-circle" => {
                Some("256,152 336,214 305,320 207,320 176,214")
            }
            "layer-foreground-star-on-circle" => Some(
                "256,152 285,231 372,232 302,281 327,360 256,313 185,360 210,281 140,232 227,231",
            ),
            _ => None,
        }
    }

    fn foreground_polygon_on_circle_point_count(&self) -> usize {
        self.foreground_polygon_on_circle_points()
            .map(|points| points.split_whitespace().count())
            .unwrap_or(0)
    }

    fn expected_same_color_split_candidate(&self) -> Option<(&'static str, &'static str)> {
        match self.primitive_kind {
            "same_color_overlap_ambiguity"
            | "same_color_offset_overlap_ambiguity"
            | "same_color_t_overlap_ambiguity" => Some((
                "same_color_two_rectangle_split",
                "two_axis_aligned_rectangles",
            )),
            "same_color_three_overlap_ambiguity" => Some((
                "same_color_three_rectangle_split",
                "three_axis_aligned_rectangles",
            )),
            "same_color_circle_overlap_ambiguity" => {
                Some(("same_color_two_ellipse_split", "two_axis_aligned_circles"))
            }
            "same_color_ellipse_overlap_ambiguity" => {
                Some(("same_color_two_ellipse_split", "two_axis_aligned_ellipses"))
            }
            "same_color_polygon_overlap_ambiguity"
                if matches!(
                    self.fixture_id,
                    "mark-same-color-l-polygon-overlap-ambiguity"
                        | "mark-same-color-step-polygon-overlap-ambiguity"
                        | "mark-same-color-zigzag-polygon-overlap-ambiguity"
                        | "mark-same-color-u-polygon-overlap-ambiguity"
                        | "mark-same-color-c-polygon-overlap-ambiguity"
                        | "mark-same-color-stair-polygon-overlap-ambiguity"
                ) =>
            {
                Some((
                    "same_color_two_orthogonal_polygon_split",
                    "two_axis_aligned_orthogonal_polygons",
                ))
            }
            _ => None,
        }
    }

    fn multi_shape_kind(&self) -> &'static str {
        if self.primitive_kind == "multi_shape_circle_mark" {
            "circle"
        } else if self.primitive_kind == "multi_shape_ellipse_mark"
            || self.primitive_kind == "same_color_nonuniform_ellipse_repetition"
        {
            "ellipse"
        } else if self.primitive_kind == "multi_shape_polygon_mark"
            || self.primitive_kind == "same_color_nonuniform_polygon_repetition"
        {
            "polygon"
        } else {
            "rectangle"
        }
    }

    fn background(&self) -> Option<&'static str> {
        match self.fixture_id {
            "background-ignore-white-circle" => Some("#ffffff"),
            "background-ignore-dark-ellipse" => Some("#0f172a"),
            _ => None,
        }
    }

    fn input_rasters(&self) -> Vec<FixtureRasterInput> {
        if matches!(
            self.fixture_id,
            "degradation-lowres-circle"
                | "degradation-lowres-ellipse"
                | "degradation-lowres-rectangle"
                | "degradation-lowres-polygon"
        ) {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-64.png",
                    width: 64,
                    height: 64,
                    degradation: None,
                },
            ]
        } else if matches!(
            self.fixture_id,
            "degradation-blur-circle"
                | "degradation-blur-ellipse"
                | "degradation-blur-rectangle"
                | "degradation-blur-polygon"
        ) {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-blur-128.png",
                    width: 128,
                    height: 128,
                    degradation: Some(RasterDegradation::BoxBlurred { radius: 1 }),
                },
            ]
        } else if matches!(
            self.fixture_id,
            "degradation-compression-circle"
                | "degradation-compression-ellipse"
                | "degradation-compression-rectangle"
                | "degradation-compression-polygon"
        ) {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-compressed-128.png",
                    width: 128,
                    height: 128,
                    degradation: Some(RasterDegradation::JpegCompressed { quality: 50 }),
                },
            ]
        } else if matches!(
            self.fixture_id,
            "degradation-noise-circle"
                | "degradation-noise-ellipse"
                | "degradation-noise-rectangle"
                | "degradation-noise-polygon"
        ) {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-noise-128.png",
                    width: 128,
                    height: 128,
                    degradation: Some(RasterDegradation::Noisy { amplitude: 4 }),
                },
            ]
        } else if matches!(
            self.fixture_id,
            "degradation-palette-circle"
                | "degradation-palette-ellipse"
                | "degradation-palette-rectangle"
                | "degradation-palette-polygon"
        ) {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-palette-128.png",
                    width: 128,
                    height: 128,
                    degradation: Some(RasterDegradation::PaletteReduced),
                },
            ]
        } else {
            vec![
                FixtureRasterInput {
                    path: "input-512.png",
                    width: 512,
                    height: 512,
                    degradation: None,
                },
                FixtureRasterInput {
                    path: "input-256.png",
                    width: 256,
                    height: 256,
                    degradation: None,
                },
            ]
        }
    }

    fn baseline_vectorize_local_max_gate(&self) -> f64 {
        if self.fixture_id == "background-ignore-dark-ellipse" {
            0.39
        } else if self.fixture_id == "degradation-blur-ellipse" {
            0.271
        } else if self.family == "synthetic-logo" {
            0.31
        } else if self.background().is_some() {
            0.36
        } else {
            0.27
        }
    }

    fn baseline_vectorize_pixel_gate(&self) -> f64 {
        if self.fixture_id == "mark-same-color-repeat-stars-grid"
            || self.primitive_kind == "lettering_lobe_bridge_mark"
        {
            0.0015
        } else {
            0.001
        }
    }

    fn baseline_vectorize_edge_gate(&self) -> f64 {
        if self.primitive_kind == "multi_shape_polygon_mark"
            || self.primitive_kind == "same_color_nonuniform_polygon_repetition"
        {
            0.045
        } else {
            0.04
        }
    }

    fn baseline_vectorize_path_count_gate(&self) -> f64 {
        if self.primitive_kind == "foreground_circle_on_rectangle"
            || self.primitive_kind == "foreground_circle_on_white_rectangle"
            || self.primitive_kind == "foreground_polygon_on_circle"
            || self.primitive_kind == "foreground_circle_on_ellipse"
            || self.primitive_kind == "foreground_ellipse_on_ellipse"
            || self.primitive_kind == "foreground_circle_on_circle"
            || self.primitive_kind == "foreground_rectangle_on_ellipse"
            || self.primitive_kind == "foreground_triangle_on_ellipse"
            || self.primitive_kind == "foreground_polygon_on_ellipse"
            || self.primitive_kind == "foreground_rectangle_on_circle"
            || self.primitive_kind == "foreground_ellipse_on_rectangle"
            || self.primitive_kind == "foreground_ellipse_on_circle"
            || self.primitive_kind == "foreground_offset_ellipse_on_rectangle"
            || self.primitive_kind == "foreground_offset_circle_on_rectangle"
            || self.primitive_kind == "foreground_small_circle_on_rectangle"
            || self.primitive_kind == "foreground_triangle_on_rectangle"
            || self.primitive_kind == "foreground_diamond_on_rectangle"
            || self.primitive_kind == "foreground_offset_triangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_offset_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_rotated_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_irregular_polygon_on_rectangle"
            || self.primitive_kind == "foreground_offset_star_on_rectangle"
            || self.primitive_kind == "foreground_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_star_on_rectangle"
            || self.is_round_occlusion_pair()
        {
            32.0
        } else {
            self.unique_palette_count() as f64
        }
    }

    fn baseline_vectorize_node_count_gate(&self) -> f64 {
        if self.fixture_id == "layer-foreground-star-on-circle" {
            6200.0
        } else if self.primitive_kind == "foreground_star_on_rectangle"
            || self.primitive_kind == "foreground_offset_star_on_rectangle"
        {
            6000.0
        } else if self.primitive_kind == "foreground_polygon_on_ellipse"
            || self.primitive_kind == "foreground_irregular_polygon_on_rectangle"
        {
            5000.0
        } else if self.primitive_kind == "foreground_polygon_on_circle" {
            4200.0
        } else if self.is_round_occlusion_pair() {
            3200.0
        } else if self.fixture_id == "mark-same-color-repeat-stars-grid" {
            2400.0
        } else if self.primitive_kind == "foreground_circle_on_rectangle"
            || self.primitive_kind == "foreground_circle_on_white_rectangle"
            || self.primitive_kind == "foreground_circle_on_ellipse"
            || self.primitive_kind == "foreground_ellipse_on_ellipse"
            || self.primitive_kind == "foreground_circle_on_circle"
            || self.primitive_kind == "foreground_rectangle_on_ellipse"
            || self.primitive_kind == "foreground_triangle_on_ellipse"
            || self.primitive_kind == "foreground_polygon_on_ellipse"
            || self.primitive_kind == "foreground_rectangle_on_circle"
            || self.primitive_kind == "foreground_ellipse_on_rectangle"
            || self.primitive_kind == "foreground_ellipse_on_circle"
            || self.primitive_kind == "foreground_offset_ellipse_on_rectangle"
            || self.primitive_kind == "foreground_offset_circle_on_rectangle"
            || self.primitive_kind == "foreground_small_circle_on_rectangle"
            || self.primitive_kind == "foreground_triangle_on_rectangle"
            || self.primitive_kind == "foreground_diamond_on_rectangle"
            || self.primitive_kind == "foreground_offset_triangle_on_rectangle"
            || self.primitive_kind == "foreground_offset_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_offset_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_rotated_rectangle_on_rectangle"
            || self.primitive_kind == "foreground_irregular_polygon_on_rectangle"
            || self.primitive_kind == "foreground_offset_star_on_rectangle"
            || self.primitive_kind == "foreground_pentagon_on_rectangle"
            || self.primitive_kind == "foreground_hexagon_on_rectangle"
            || self.primitive_kind == "foreground_star_on_rectangle"
        {
            3600.0
        } else {
            1400.0
        }
    }

    fn is_round_occlusion_pair(&self) -> bool {
        matches!(
            self.primitive_kind,
            "occlusion_circle_behind_circle_pair"
                | "occlusion_circle_behind_ellipse_pair"
                | "occlusion_ellipse_behind_circle_pair"
                | "occlusion_ellipse_behind_ellipse_pair"
        )
    }
}

fn expected_same_color_split_candidate_evidence(
    candidate_kind: &str,
    primitive_fit: &str,
) -> Vec<&'static str> {
    if candidate_kind == "same_color_two_orthogonal_polygon_split" {
        vec![
            "orthogonal_polygon_fit",
            "bridge_overlap_separates_two_lobes",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    } else if primitive_fit == "two_axis_aligned_circles"
        || primitive_fit == "two_axis_aligned_ellipses"
    {
        vec![
            "axis_aligned_ellipse_fit",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    } else {
        vec![
            "exact_rectangular_union",
            "axis_alignment",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct StrokeSymmetry {
    kind: &'static str,
    axis_x: Option<f64>,
    axis_y: Option<f64>,
    point_pairs: usize,
}

fn reflection_symmetry(points: &[[f64; 2]]) -> Option<StrokeSymmetry> {
    vertical_reflection_symmetry(points).or_else(|| horizontal_reflection_symmetry(points))
}

fn vertical_reflection_symmetry(points: &[[f64; 2]]) -> Option<StrokeSymmetry> {
    if points.len() < 3 {
        return None;
    }

    let mut axis_x: Option<f64> = None;
    let point_pairs = points.len() / 2;
    for index in 0..point_pairs {
        let left = points[index];
        let right = points[points.len() - 1 - index];
        if (left[1] - right[1]).abs() > 0.001 {
            return None;
        }
        let pair_axis = (left[0] + right[0]) / 2.0;
        if let Some(axis_x) = axis_x {
            if (axis_x - pair_axis).abs() > 0.001 {
                return None;
            }
        } else {
            axis_x = Some(pair_axis);
        }
    }

    let axis_x = axis_x?;
    if points.len() % 2 == 1 {
        let center = points[points.len() / 2];
        if (center[0] - axis_x).abs() > 0.001 {
            return None;
        }
    }

    Some(StrokeSymmetry {
        kind: "vertical_reflection",
        axis_x: Some(axis_x),
        axis_y: None,
        point_pairs,
    })
}

fn horizontal_reflection_symmetry(points: &[[f64; 2]]) -> Option<StrokeSymmetry> {
    if points.len() < 3 {
        return None;
    }

    let mut axis_y: Option<f64> = None;
    let point_pairs = points.len() / 2;
    for index in 0..point_pairs {
        let top = points[index];
        let bottom = points[points.len() - 1 - index];
        if (top[0] - bottom[0]).abs() > 0.001 {
            return None;
        }
        let pair_axis = (top[1] + bottom[1]) / 2.0;
        if let Some(axis_y) = axis_y {
            if (axis_y - pair_axis).abs() > 0.001 {
                return None;
            }
        } else {
            axis_y = Some(pair_axis);
        }
    }

    let axis_y = axis_y?;
    if points.len() % 2 == 1 {
        let center = points[points.len() / 2];
        if (center[1] - axis_y).abs() > 0.001 {
            return None;
        }
    }

    Some(StrokeSymmetry {
        kind: "horizontal_reflection",
        axis_x: None,
        axis_y: Some(axis_y),
        point_pairs,
    })
}

fn gradient_foreground_expected_strategy(kind: &str) -> &'static str {
    match kind {
        "circle" => "foreground-circle-layer",
        "ellipse" => "foreground-ellipse-layer",
        "rounded_rectangle" => "foreground-rounded-rectangle-layer",
        _ => "foreground-rectangle-layer",
    }
}

fn minimal_fixture_specs() -> Vec<&'static PrimitiveFixtureSpec> {
    vec![
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-circle-behind-rectangle",
            title: "Circle Behind Rectangle Occlusion",
            primitive_kind: "occlusion_pair",
            family: "layer_occlusion",
            svg_body: r##"  <circle id="shape_000" cx="224" cy="256" r="128" fill="#1f6feb"/>
  <rect id="shape_001" x="224" y="128" width="176" height="256" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-circle-behind-circle",
            title: "Circle Behind Circle Occlusion",
            primitive_kind: "occlusion_circle_behind_circle_pair",
            family: "layer_occlusion",
            svg_body: r##"  <circle id="shape_000" cx="224" cy="256" r="128" fill="#1f6feb"/>
  <circle id="shape_001" cx="320" cy="256" r="96" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-ellipse-behind-rectangle",
            title: "Ellipse Behind Rectangle Occlusion",
            primitive_kind: "occlusion_ellipse_pair",
            family: "layer_occlusion",
            svg_body: r##"  <ellipse id="shape_000" cx="224" cy="256" rx="144" ry="96" fill="#1f6feb"/>
  <rect id="shape_001" x="224" y="160" width="184" height="192" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-circle-behind-ellipse",
            title: "Circle Behind Ellipse Occlusion",
            primitive_kind: "occlusion_circle_behind_ellipse_pair",
            family: "layer_occlusion",
            svg_body: r##"  <circle id="shape_000" cx="224" cy="256" r="128" fill="#1f6feb"/>
  <ellipse id="shape_001" cx="320" cy="256" rx="112" ry="80" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-ellipse-behind-circle",
            title: "Ellipse Behind Circle Occlusion",
            primitive_kind: "occlusion_ellipse_behind_circle_pair",
            family: "layer_occlusion",
            svg_body: r##"  <ellipse id="shape_000" cx="224" cy="256" rx="144" ry="96" fill="#1f6feb"/>
  <circle id="shape_001" cx="320" cy="184" r="80" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-occlusion-ellipse-behind-ellipse",
            title: "Ellipse Behind Ellipse Occlusion",
            primitive_kind: "occlusion_ellipse_behind_ellipse_pair",
            family: "layer_occlusion",
            svg_body: r##"  <ellipse id="shape_000" cx="224" cy="256" rx="144" ry="96" fill="#1f6feb"/>
  <ellipse id="shape_001" cx="320" cy="184" rx="112" ry="72" fill="#d73a49"/>"##,
            palette: &["#1f6feb", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-circle-in-square",
            title: "Circle Cutout in Square",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M112 112 H400 V400 H112 Z M256 184 A72 72 0 1 0 256 328 A72 72 0 1 0 256 184 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-ellipse-in-rectangle",
            title: "Ellipse Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 128 H416 V384 H96 Z M352 256 A96 64 0 1 0 160 256 A96 64 0 1 0 352 256 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-rectangle-in-rectangle",
            title: "Rectangle Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 128 H416 V384 H96 Z M184 200 H328 V296 H184 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-rounded-rectangle-in-rectangle",
            title: "Rounded Rectangle Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 128 H416 V384 H96 Z M208 200 H304 A32 32 0 0 1 336 232 V264 A32 32 0 0 1 304 296 H208 A32 32 0 0 1 176 264 V232 A32 32 0 0 1 208 200 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-line-in-rectangle",
            title: "Line Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 128 H416 V384 H96 Z M160 240 H352 V272 H160 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-cross-in-rectangle",
            title: "Cross Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 112 H416 V400 H96 Z M232 176 H280 V232 H336 V280 H280 V336 H232 V280 H176 V232 H232 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-double-rectangles-in-rectangle",
            title: "Double Rectangle Cutouts in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 112 H416 V400 H96 Z M184 176 H328 V224 H184 Z M184 288 H328 V336 H184 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-ellipse-and-rectangle-in-rectangle",
            title: "Ellipse and Rectangle Cutouts in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 112 H416 V400 H96 Z M344 192 A88 48 0 1 0 168 192 A88 48 0 1 0 344 192 Z M184 288 H328 V336 H184 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-cutout-offset-circle-in-rectangle",
            title: "Offset Circle Cutout in Rectangle",
            primitive_kind: "compound_path",
            family: "region_graph_basic",
            svg_body: r##"  <path id="shape_000" fill="#1d4ed8" fill-rule="evenodd" d="M96 136 H416 V376 H96 Z M304 200 A56 56 0 1 0 304 312 A56 56 0 1 0 304 200 Z"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-circle-on-rectangle",
            title: "Foreground Circle on Rectangle Layer",
            primitive_kind: "foreground_circle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="112" y="136" width="288" height="240" fill="#1d4ed8"/>
  <circle id="shape_001" cx="256" cy="256" r="72" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-ellipse-on-rectangle",
            title: "Foreground Ellipse on Rectangle Layer",
            primitive_kind: "foreground_ellipse_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <ellipse id="shape_001" cx="304" cy="256" rx="80" ry="56" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-circle-on-ellipse",
            title: "Foreground Circle on Ellipse Layer",
            primitive_kind: "foreground_circle_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <circle id="shape_001" cx="288" cy="248" r="56" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-rectangle-on-ellipse",
            title: "Foreground Rectangle on Ellipse Layer",
            primitive_kind: "foreground_rectangle_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <rect id="shape_001" x="260" y="208" width="88" height="88" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-triangle-on-ellipse",
            title: "Foreground Triangle on Ellipse Layer",
            primitive_kind: "foreground_triangle_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,168 300,336 212,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-ellipse-on-ellipse",
            title: "Foreground Ellipse on Ellipse Layer",
            primitive_kind: "foreground_ellipse_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <ellipse id="shape_001" cx="304" cy="252" rx="72" ry="44" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-pentagon-on-ellipse",
            title: "Foreground Pentagon on Ellipse Layer",
            primitive_kind: "foreground_polygon_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,168 332,226 303,324 209,324 180,226" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-star-on-ellipse",
            title: "Foreground Star on Ellipse Layer",
            primitive_kind: "foreground_polygon_on_ellipse",
            family: "layer_foreground",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="160" ry="104" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,168 283,231 352,232 298,275 316,344 256,307 196,344 214,275 160,232 229,231" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-circle-on-circle",
            title: "Foreground Circle on Circle Layer",
            primitive_kind: "foreground_circle_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <circle id="shape_001" cx="300" cy="244" r="52" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-ellipse-on-circle",
            title: "Foreground Ellipse on Circle Layer",
            primitive_kind: "foreground_ellipse_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <ellipse id="shape_001" cx="304" cy="252" rx="72" ry="44" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-rectangle-on-circle",
            title: "Foreground Rectangle on Circle Layer",
            primitive_kind: "foreground_rectangle_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <rect id="shape_001" x="276" y="210" width="80" height="92" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-triangle-on-circle",
            title: "Foreground Triangle on Circle Layer",
            primitive_kind: "foreground_polygon_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,144 336,336 176,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-pentagon-on-circle",
            title: "Foreground Pentagon on Circle Layer",
            primitive_kind: "foreground_polygon_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,152 336,214 305,320 207,320 176,214" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-star-on-circle",
            title: "Foreground Star on Circle Layer",
            primitive_kind: "foreground_polygon_on_circle",
            family: "layer_foreground",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,152 285,231 372,232 302,281 327,360 256,313 185,360 210,281 140,232 227,231" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-hexagon-on-rectangle",
            title: "Foreground Hexagon on Rectangle Layer",
            primitive_kind: "foreground_hexagon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,176 324,216 324,296 256,336 188,296 188,216" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-diamond-on-rectangle",
            title: "Foreground Diamond on Rectangle Layer",
            primitive_kind: "foreground_diamond_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,168 344,256 256,344 168,256" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-star-on-rectangle",
            title: "Foreground Star on Rectangle Layer",
            primitive_kind: "foreground_star_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,152 285,231 372,232 302,281 327,360 256,313 185,360 210,281 140,232 227,231" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-circle-on-rectangle",
            title: "Offset Foreground Circle on Rectangle Layer",
            primitive_kind: "foreground_offset_circle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="136" width="320" height="240" fill="#1d4ed8"/>
  <circle id="shape_001" cx="304" cy="256" r="72" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-ellipse-on-rectangle",
            title: "Offset Foreground Ellipse on Rectangle Layer",
            primitive_kind: "foreground_offset_ellipse_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <ellipse id="shape_001" cx="320" cy="248" rx="72" ry="48" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-hexagon-on-rectangle",
            title: "Offset Foreground Hexagon on Rectangle Layer",
            primitive_kind: "foreground_offset_hexagon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="304,160 372,200 372,280 304,320 236,280 236,200" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-rotated-rectangle-on-rectangle",
            title: "Rotated Foreground Rectangle on Rectangle Layer",
            primitive_kind: "foreground_rotated_rectangle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="242,171 356,237 318,313 204,247" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-scalene-triangle-on-rectangle",
            title: "Scalene Triangle Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="184,336 292,168 376,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-skew-quadrilateral-on-rectangle",
            title: "Skew Quadrilateral Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="168,192 352,168 384,296 224,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-irregular-pentagon-on-rectangle",
            title: "Irregular Pentagon Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="232,168 368,216 344,344 212,328 152,232" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-left-scalene-triangle-on-rectangle",
            title: "Left Scalene Triangle Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="136,184 272,216 192,344" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-trapezoid-on-rectangle",
            title: "Trapezoid Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="168,184 352,184 392,328 216,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-irregular-wide-pentagon-on-rectangle",
            title: "Wide Irregular Pentagon Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="168,216 296,176 384,232 344,312 200,320" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-right-scalene-triangle-on-rectangle",
            title: "Right Scalene Triangle Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="280,176 392,216 336,344" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-narrow-quadrilateral-on-rectangle",
            title: "Narrow Quadrilateral Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="232,160 336,192 312,352 192,304" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-notched-pentagon-on-rectangle",
            title: "Mirrored Irregular Pentagon Foreground on Rectangle Layer",
            primitive_kind: "foreground_irregular_polygon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="280,168 360,232 300,328 168,344 144,216" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-rectangle-on-rectangle",
            title: "Offset Foreground Rectangle on Rectangle Layer",
            primitive_kind: "foreground_offset_rectangle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="88" y="136" width="336" height="232" fill="#1d4ed8"/>
  <rect id="shape_001" x="144" y="208" width="128" height="88" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-star-on-rectangle",
            title: "Offset Foreground Star on Rectangle Layer",
            primitive_kind: "foreground_offset_star_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="304,160 333,239 420,240 350,289 375,368 304,321 233,368 258,289 188,240 275,239" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-pentagon-on-rectangle",
            title: "Offset Foreground Pentagon on Rectangle Layer",
            primitive_kind: "foreground_offset_pentagon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="304,160 384,221 353,320 255,320 224,221" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-offset-triangle-on-rectangle",
            title: "Offset Foreground Triangle on Rectangle Layer",
            primitive_kind: "foreground_offset_triangle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="80" y="128" width="352" height="256" fill="#1d4ed8"/>
  <polygon id="shape_001" points="304,160 368,320 240,320" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-pentagon-on-rectangle",
            title: "Foreground Pentagon on Rectangle Layer",
            primitive_kind: "foreground_pentagon_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,176 328,231 300,320 212,320 184,231" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-rectangle-on-rectangle",
            title: "Foreground Rectangle on Rectangle Layer",
            primitive_kind: "foreground_rectangle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <rect id="shape_001" x="280" y="192" width="80" height="96" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-small-circle-on-rectangle",
            title: "Small Foreground Circle on Rectangle Layer",
            primitive_kind: "foreground_small_circle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="88" y="160" width="336" height="192" fill="#1d4ed8"/>
  <circle id="shape_001" cx="188" cy="224" r="48" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "layer-foreground-triangle-on-rectangle",
            title: "Foreground Triangle on Rectangle Layer",
            primitive_kind: "foreground_triangle_on_rectangle",
            family: "layer_foreground",
            svg_body: r##"  <rect id="shape_000" x="96" y="144" width="320" height="224" fill="#1d4ed8"/>
  <polygon id="shape_001" points="256,168 300,336 212,336" fill="#f97316"/>"##,
            palette: &["#1d4ed8", "#f97316"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-two-color-blocks",
            title: "Two-Color Block Mark",
            primitive_kind: "multi_shape_mark",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="96" y="128" width="160" height="256" fill="#0969da"/>
  <rect id="shape_001" x="256" y="128" width="160" height="256" fill="#d73a49"/>"##,
            palette: &["#0969da", "#d73a49"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-blocks",
            title: "Same-Color Repeated Blocks",
            primitive_kind: "multi_shape_mark",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="88" y="160" width="80" height="192" fill="#0969da"/>
  <rect id="shape_001" x="216" y="160" width="80" height="192" fill="#0969da"/>
  <rect id="shape_002" x="344" y="160" width="80" height="192" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-blocks-vertical",
            title: "Vertical Same-Color Repeated Blocks",
            primitive_kind: "multi_shape_mark",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="160" y="88" width="192" height="80" fill="#0969da"/>
  <rect id="shape_001" x="160" y="216" width="192" height="80" fill="#0969da"/>
  <rect id="shape_002" x="160" y="344" width="192" height="80" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-blocks-grid",
            title: "Grid Same-Color Repeated Blocks",
            primitive_kind: "multi_shape_mark",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="96" y="136" width="64" height="64" fill="#0969da"/>
  <rect id="shape_001" x="224" y="136" width="64" height="64" fill="#0969da"/>
  <rect id="shape_002" x="352" y="136" width="64" height="64" fill="#0969da"/>
  <rect id="shape_003" x="96" y="280" width="64" height="64" fill="#0969da"/>
  <rect id="shape_004" x="224" y="280" width="64" height="64" fill="#0969da"/>
  <rect id="shape_005" x="352" y="280" width="64" height="64" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-blocks",
            title: "Same-Color Nonuniform Repeated Blocks",
            primitive_kind: "same_color_nonuniform_repetition",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="80" y="160" width="80" height="192" fill="#0969da"/>
  <rect id="shape_001" x="216" y="160" width="80" height="192" fill="#0969da"/>
  <rect id="shape_002" x="368" y="160" width="80" height="192" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-ellipses",
            title: "Same-Color Nonuniform Repeated Ellipses",
            primitive_kind: "same_color_nonuniform_ellipse_repetition",
            family: "mark",
            svg_body: r##"  <ellipse id="shape_000" cx="120" cy="256" rx="48" ry="32" fill="#0969da"/>
  <ellipse id="shape_001" cx="240" cy="256" rx="48" ry="32" fill="#0969da"/>
  <ellipse id="shape_002" cx="384" cy="256" rx="48" ry="32" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-triangles",
            title: "Same-Color Nonuniform Repeated Triangles",
            primitive_kind: "same_color_nonuniform_polygon_repetition",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="64,352 112,160 160,352" fill="#0969da"/>
  <polygon id="shape_001" points="200,352 248,160 296,352" fill="#0969da"/>
  <polygon id="shape_002" points="352,352 400,160 448,352" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-hexagons",
            title: "Same-Color Nonuniform Repeated Hexagons",
            primitive_kind: "same_color_nonuniform_polygon_repetition",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="112,176 180,216 180,296 112,336 44,296 44,216" fill="#0969da"/>
  <polygon id="shape_001" points="256,176 324,216 324,296 256,336 188,296 188,216" fill="#0969da"/>
  <polygon id="shape_002" points="408,176 476,216 476,296 408,336 340,296 340,216" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-pentagons",
            title: "Same-Color Nonuniform Repeated Pentagons",
            primitive_kind: "same_color_nonuniform_polygon_repetition",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="104,176 176,231 148,320 60,320 32,231" fill="#0969da"/>
  <polygon id="shape_001" points="256,176 328,231 300,320 212,320 184,231" fill="#0969da"/>
  <polygon id="shape_002" points="416,176 488,231 460,320 372,320 344,231" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-nonuniform-repeat-stars",
            title: "Same-Color Nonuniform Repeated Stars",
            primitive_kind: "same_color_nonuniform_polygon_repetition",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="92,188 109,239 160,240 119,273 134,324 92,293 50,324 65,273 24,240 75,239" fill="#0969da"/>
  <polygon id="shape_001" points="252,188 269,239 320,240 279,273 294,324 252,293 210,324 225,273 184,240 235,239" fill="#0969da"/>
  <polygon id="shape_002" points="408,188 425,239 476,240 435,273 450,324 408,293 366,324 381,273 340,240 391,239" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-rectangles-export-equivalence",
            title: "Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="128" height="128" fill="#0969da"/>
  <rect id="source_shape_001" x="256" y="192" width="128" height="128" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-rectangles-vertical-export-equivalence",
            title: "Vertical Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="256" height="64" fill="#0969da"/>
  <rect id="source_shape_001" x="128" y="256" width="256" height="64" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-uneven-rectangles-export-equivalence",
            title: "Uneven Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="96" height="128" fill="#0969da"/>
  <rect id="source_shape_001" x="224" y="192" width="160" height="128" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-three-rectangles-export-equivalence",
            title: "Three Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="80" height="128" fill="#0969da"/>
  <rect id="source_shape_001" x="208" y="192" width="96" height="128" fill="#0969da"/>
  <rect id="source_shape_002" x="304" y="192" width="80" height="128" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-grid-rectangles-export-equivalence",
            title: "Grid Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="128" height="64" fill="#0969da"/>
  <rect id="source_shape_001" x="256" y="192" width="128" height="64" fill="#0969da"/>
  <rect id="source_shape_002" x="128" y="256" width="128" height="64" fill="#0969da"/>
  <rect id="source_shape_003" x="256" y="256" width="128" height="64" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-four-rectangles-export-equivalence",
            title: "Four Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="64" height="128" fill="#0969da"/>
  <rect id="source_shape_001" x="192" y="192" width="64" height="128" fill="#0969da"/>
  <rect id="source_shape_002" x="256" y="192" width="64" height="128" fill="#0969da"/>
  <rect id="source_shape_003" x="320" y="192" width="64" height="128" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-vertical-three-rectangles-export-equivalence",
            title: "Vertical Three Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="256" height="40" fill="#0969da"/>
  <rect id="source_shape_001" x="128" y="232" width="256" height="48" fill="#0969da"/>
  <rect id="source_shape_002" x="128" y="280" width="256" height="40" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-abutting-tiled-rectangles-export-equivalence",
            title: "Tiled Abutting Rectangles Export Equivalence",
            primitive_kind: "export_equivalent_abutting_rectangles",
            family: "mark",
            svg_body: r##"  <rect id="source_shape_000" x="128" y="192" width="96" height="128" fill="#0969da"/>
  <rect id="source_shape_001" x="224" y="192" width="160" height="64" fill="#0969da"/>
  <rect id="source_shape_002" x="224" y="256" width="160" height="64" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-overlap-ambiguity",
            title: "Same-Color Overlap Ambiguity",
            primitive_kind: "same_color_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="128" y="176" width="256" height="96" fill="#0969da"/>
  <rect id="shape_001" x="208" y="96" width="96" height="320" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-offset-overlap-ambiguity",
            title: "Offset Same-Color Overlap Ambiguity",
            primitive_kind: "same_color_offset_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="104" y="192" width="272" height="96" fill="#0969da"/>
  <rect id="shape_001" x="248" y="112" width="96" height="256" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-three-overlap-ambiguity",
            title: "Three-Shape Same-Color Overlap Ambiguity",
            primitive_kind: "same_color_three_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="104" y="208" width="304" height="96" fill="#0969da"/>
  <rect id="shape_001" x="152" y="128" width="80" height="256" fill="#0969da"/>
  <rect id="shape_002" x="304" y="128" width="80" height="256" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-circle-overlap-ambiguity",
            title: "Same-Color Circle Overlap Ambiguity",
            primitive_kind: "same_color_circle_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <circle id="shape_000" cx="162" cy="256" r="96" fill="#0969da"/>
  <circle id="shape_001" cx="350" cy="256" r="96" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-t-overlap-ambiguity",
            title: "Same-Color T Overlap Ambiguity",
            primitive_kind: "same_color_t_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <rect id="shape_000" x="104" y="128" width="304" height="96" fill="#0969da"/>
  <rect id="shape_001" x="208" y="128" width="96" height="256" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-ellipse-overlap-ambiguity",
            title: "Same-Color Ellipse Overlap Ambiguity",
            primitive_kind: "same_color_ellipse_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <ellipse id="shape_000" cx="176" cy="256" rx="104" ry="80" fill="#0969da"/>
  <ellipse id="shape_001" cx="336" cy="256" rx="104" ry="80" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-l-polygon-overlap-ambiguity",
            title: "Same-Color L-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="112,176 240,176 240,224 192,224 192,352 112,352" fill="#0969da"/>
  <polygon id="shape_001" points="208,144 384,144 384,272 320,272 320,208 208,208" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-step-polygon-overlap-ambiguity",
            title: "Same-Color Step-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="112,176 256,176 256,224 208,224 208,304 304,304 304,352 112,352" fill="#0969da"/>
  <polygon id="shape_001" points="224,144 400,144 400,320 352,320 352,240 272,240 272,192 224,192" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-zigzag-polygon-overlap-ambiguity",
            title: "Same-Color Zigzag-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="104,192 248,192 248,240 200,240 200,288 296,288 296,336 104,336" fill="#0969da"/>
  <polygon id="shape_001" points="216,160 408,160 408,304 360,304 360,256 264,256 264,208 216,208" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-u-polygon-overlap-ambiguity",
            title: "Same-Color U-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="104,160 344,160 344,336 288,336 288,224 160,224 160,336 104,336" fill="#0969da"/>
  <polygon id="shape_001" points="184,128 408,128 408,288 352,288 352,192 240,192 240,384 184,384" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-c-polygon-overlap-ambiguity",
            title: "Same-Color C-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="96,152 336,152 336,208 168,208 168,304 336,304 336,360 96,360" fill="#0969da"/>
  <polygon id="shape_001" points="216,104 416,104 416,160 288,160 288,232 416,232 416,288 216,288" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-stair-polygon-overlap-ambiguity",
            title: "Same-Color Stair-Polygon Overlap Ambiguity",
            primitive_kind: "same_color_polygon_overlap_ambiguity",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="96,176 224,176 224,224 272,224 272,272 320,272 320,352 96,352" fill="#0969da"/>
  <polygon id="shape_001" points="192,128 416,128 416,304 368,304 368,256 304,256 304,208 240,208 240,176 192,176" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-dots",
            title: "Same-Color Repeated Dots",
            primitive_kind: "multi_shape_circle_mark",
            family: "mark",
            svg_body: r##"  <circle id="shape_000" cx="128" cy="256" r="48" fill="#0969da"/>
  <circle id="shape_001" cx="256" cy="256" r="48" fill="#0969da"/>
  <circle id="shape_002" cx="384" cy="256" r="48" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-ellipses",
            title: "Same-Color Repeated Ellipses",
            primitive_kind: "multi_shape_ellipse_mark",
            family: "mark",
            svg_body: r##"  <ellipse id="shape_000" cx="128" cy="256" rx="56" ry="36" fill="#0969da"/>
  <ellipse id="shape_001" cx="256" cy="256" rx="56" ry="36" fill="#0969da"/>
  <ellipse id="shape_002" cx="384" cy="256" rx="56" ry="36" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-dots-grid",
            title: "Grid Same-Color Repeated Dots",
            primitive_kind: "multi_shape_circle_mark",
            family: "mark",
            svg_body: r##"  <circle id="shape_000" cx="128" cy="176" r="32" fill="#0969da"/>
  <circle id="shape_001" cx="256" cy="176" r="32" fill="#0969da"/>
  <circle id="shape_002" cx="384" cy="176" r="32" fill="#0969da"/>
  <circle id="shape_003" cx="128" cy="336" r="32" fill="#0969da"/>
  <circle id="shape_004" cx="256" cy="336" r="32" fill="#0969da"/>
  <circle id="shape_005" cx="384" cy="336" r="32" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-ellipses-grid",
            title: "Grid Same-Color Repeated Ellipses",
            primitive_kind: "multi_shape_ellipse_mark",
            family: "mark",
            svg_body: r##"  <ellipse id="shape_000" cx="128" cy="176" rx="44" ry="28" fill="#0969da"/>
  <ellipse id="shape_001" cx="256" cy="176" rx="44" ry="28" fill="#0969da"/>
  <ellipse id="shape_002" cx="384" cy="176" rx="44" ry="28" fill="#0969da"/>
  <ellipse id="shape_003" cx="128" cy="336" rx="44" ry="28" fill="#0969da"/>
  <ellipse id="shape_004" cx="256" cy="336" rx="44" ry="28" fill="#0969da"/>
  <ellipse id="shape_005" cx="384" cy="336" rx="44" ry="28" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-triangles",
            title: "Same-Color Repeated Triangles",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="80,352 128,160 176,352" fill="#0969da"/>
  <polygon id="shape_001" points="208,352 256,160 304,352" fill="#0969da"/>
  <polygon id="shape_002" points="336,352 384,160 432,352" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-triangles-grid",
            title: "Grid Same-Color Repeated Triangles",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="80,224 128,80 176,224" fill="#0969da"/>
  <polygon id="shape_001" points="208,224 256,80 304,224" fill="#0969da"/>
  <polygon id="shape_002" points="336,224 384,80 432,224" fill="#0969da"/>
  <polygon id="shape_003" points="80,432 128,288 176,432" fill="#0969da"/>
  <polygon id="shape_004" points="208,432 256,288 304,432" fill="#0969da"/>
  <polygon id="shape_005" points="336,432 384,288 432,432" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-dots-vertical",
            title: "Vertical Same-Color Repeated Dots",
            primitive_kind: "multi_shape_circle_mark",
            family: "mark",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="96" r="48" fill="#0969da"/>
  <circle id="shape_001" cx="256" cy="256" r="48" fill="#0969da"/>
  <circle id="shape_002" cx="256" cy="416" r="48" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-ellipses-vertical",
            title: "Vertical Same-Color Repeated Ellipses",
            primitive_kind: "multi_shape_ellipse_mark",
            family: "mark",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="104" rx="56" ry="36" fill="#0969da"/>
  <ellipse id="shape_001" cx="256" cy="256" rx="56" ry="36" fill="#0969da"/>
  <ellipse id="shape_002" cx="256" cy="408" rx="56" ry="36" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-triangles-vertical",
            title: "Vertical Same-Color Repeated Triangles",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="224,176 256,48 288,176" fill="#0969da"/>
  <polygon id="shape_001" points="224,320 256,192 288,320" fill="#0969da"/>
  <polygon id="shape_002" points="224,464 256,336 288,464" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-hexagons",
            title: "Same-Color Repeated Hexagons",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="112,176 180,216 180,296 112,336 44,296 44,216" fill="#0969da"/>
  <polygon id="shape_001" points="256,176 324,216 324,296 256,336 188,296 188,216" fill="#0969da"/>
  <polygon id="shape_002" points="400,176 468,216 468,296 400,336 332,296 332,216" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-hexagons-grid",
            title: "Grid Same-Color Repeated Hexagons",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="128,92 176,120 176,176 128,204 80,176 80,120" fill="#0969da"/>
  <polygon id="shape_001" points="256,92 304,120 304,176 256,204 208,176 208,120" fill="#0969da"/>
  <polygon id="shape_002" points="384,92 432,120 432,176 384,204 336,176 336,120" fill="#0969da"/>
  <polygon id="shape_003" points="128,300 176,328 176,384 128,412 80,384 80,328" fill="#0969da"/>
  <polygon id="shape_004" points="256,300 304,328 304,384 256,412 208,384 208,328" fill="#0969da"/>
  <polygon id="shape_005" points="384,300 432,328 432,384 384,412 336,384 336,328" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-pentagons",
            title: "Same-Color Repeated Pentagons",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="104,176 176,231 148,320 60,320 32,231" fill="#0969da"/>
  <polygon id="shape_001" points="256,176 328,231 300,320 212,320 184,231" fill="#0969da"/>
  <polygon id="shape_002" points="408,176 480,231 452,320 364,320 336,231" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-hexagons-vertical",
            title: "Vertical Same-Color Repeated Hexagons",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="256,48 304,76 304,132 256,160 208,132 208,76" fill="#0969da"/>
  <polygon id="shape_001" points="256,200 304,228 304,284 256,312 208,284 208,228" fill="#0969da"/>
  <polygon id="shape_002" points="256,352 304,380 304,436 256,464 208,436 208,380" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-pentagons-vertical",
            title: "Vertical Same-Color Repeated Pentagons",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="256,48 308,88 288,152 224,152 204,88" fill="#0969da"/>
  <polygon id="shape_001" points="256,204 308,244 288,308 224,308 204,244" fill="#0969da"/>
  <polygon id="shape_002" points="256,360 308,400 288,464 224,464 204,400" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 3,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-stars",
            title: "Same-Color Repeated Stars",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="134,156 162,230 244,231 178,278 202,352 134,308 66,352 90,278 24,231 107,230" fill="#0969da"/>
  <polygon id="shape_001" points="378,156 406,230 488,231 422,278 446,352 378,308 310,352 334,278 268,231 351,230" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 2,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-stars-grid",
            title: "Grid Same-Color Repeated Stars",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="176,48 194,96 248,97 205,128 220,176 176,147 132,176 147,128 104,97 158,96" fill="#0969da"/>
  <polygon id="shape_001" points="336,48 354,96 408,97 365,128 380,176 336,147 292,176 307,128 264,97 318,96" fill="#0969da"/>
  <polygon id="shape_002" points="176,192 194,240 248,241 205,272 220,320 176,291 132,320 147,272 104,241 158,240" fill="#0969da"/>
  <polygon id="shape_003" points="336,192 354,240 408,241 365,272 380,320 336,291 292,320 307,272 264,241 318,240" fill="#0969da"/>
  <polygon id="shape_004" points="176,336 194,384 248,385 205,416 220,464 176,435 132,464 147,416 104,385 158,384" fill="#0969da"/>
  <polygon id="shape_005" points="336,336 354,384 408,385 365,416 380,464 336,435 292,464 307,416 264,385 318,384" fill="#0969da"/>"##,
            palette: &[
                "#0969da", "#0969da", "#0969da", "#0969da", "#0969da", "#0969da",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "mark-same-color-repeat-stars-vertical",
            title: "Vertical Same-Color Repeated Stars",
            primitive_kind: "multi_shape_polygon_mark",
            family: "mark",
            svg_body: r##"  <polygon id="shape_000" points="256,48 284,122 366,123 300,170 324,244 256,200 188,244 212,170 146,123 229,122" fill="#0969da"/>
  <polygon id="shape_001" points="256,268 284,342 366,343 300,390 324,464 256,420 188,464 212,390 146,343 229,342" fill="#0969da"/>"##,
            palette: &["#0969da", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 2,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "background-ignore-white-circle",
            title: "White Background Ignored Circle",
            primitive_kind: "circle",
            family: "background",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1f6feb"/>"##,
            palette: &["#1f6feb"],
            fill: Some("#1f6feb"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "background-ignore-dark-ellipse",
            title: "Dark Background Ignored Ellipse",
            primitive_kind: "ellipse",
            family: "background",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#fbbf24"/>"##,
            palette: &["#fbbf24"],
            fill: Some("#fbbf24"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "background-real-white-rectangle-layer",
            title: "White Rectangle as Real Shape",
            primitive_kind: "foreground_circle_on_white_rectangle",
            family: "background",
            svg_body: r##"  <rect id="shape_000" x="112" y="136" width="288" height="240" fill="#ffffff"/>
  <circle id="shape_001" cx="256" cy="256" r="72" fill="#0969da"/>"##,
            palette: &["#ffffff", "#0969da"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-blur-circle",
            title: "Blurred Circle Degradation",
            primitive_kind: "circle",
            family: "degradation",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#b45309"/>"##,
            palette: &["#b45309"],
            fill: Some("#b45309"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-blur-ellipse",
            title: "Blurred Ellipse Degradation",
            primitive_kind: "ellipse",
            family: "degradation",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#a16207"/>"##,
            palette: &["#a16207"],
            fill: Some("#a16207"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-blur-rectangle",
            title: "Blurred Rectangle Degradation",
            primitive_kind: "rectangle",
            family: "degradation",
            svg_body: r##"  <rect id="shape_000" x="132" y="160" width="248" height="192" fill="#1d4ed8"/>"##,
            palette: &["#1d4ed8"],
            fill: Some("#1d4ed8"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-blur-polygon",
            title: "Blurred Polygon Degradation",
            primitive_kind: "polygon",
            family: "degradation",
            svg_body: r##"  <polygon id="shape_000" points="256,104 388,180 388,332 256,408 124,332 124,180" fill="#2563eb"/>"##,
            palette: &["#2563eb"],
            fill: Some("#2563eb"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-compression-circle",
            title: "JPEG-Compressed Circle Degradation",
            primitive_kind: "circle",
            family: "degradation",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#7c3aed"/>"##,
            palette: &["#7c3aed"],
            fill: Some("#7c3aed"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-compression-ellipse",
            title: "JPEG-Compressed Ellipse Degradation",
            primitive_kind: "ellipse",
            family: "degradation",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#7c3aed"/>"##,
            palette: &["#7c3aed"],
            fill: Some("#7c3aed"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-compression-rectangle",
            title: "JPEG-Compressed Rectangle Degradation",
            primitive_kind: "rectangle",
            family: "degradation",
            svg_body: r##"  <rect id="shape_000" x="132" y="160" width="248" height="192" fill="#6d28d9"/>"##,
            palette: &["#6d28d9"],
            fill: Some("#6d28d9"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-compression-polygon",
            title: "JPEG-Compressed Polygon Degradation",
            primitive_kind: "polygon",
            family: "degradation",
            svg_body: r##"  <polygon id="shape_000" points="256,104 388,180 388,332 256,408 124,332 124,180" fill="#6d28d9"/>"##,
            palette: &["#6d28d9"],
            fill: Some("#6d28d9"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-lowres-circle",
            title: "Low-Resolution Circle Degradation",
            primitive_kind: "circle",
            family: "degradation",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#0a7f83"/>"##,
            palette: &["#0a7f83"],
            fill: Some("#0a7f83"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-lowres-ellipse",
            title: "Low-Resolution Ellipse Degradation",
            primitive_kind: "ellipse",
            family: "degradation",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#087990"/>"##,
            palette: &["#087990"],
            fill: Some("#087990"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-lowres-rectangle",
            title: "Low-Resolution Rectangle Degradation",
            primitive_kind: "rectangle",
            family: "degradation",
            svg_body: r##"  <rect id="shape_000" x="132" y="160" width="248" height="192" fill="#0f766e"/>"##,
            palette: &["#0f766e"],
            fill: Some("#0f766e"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-lowres-polygon",
            title: "Low-Resolution Polygon Degradation",
            primitive_kind: "polygon",
            family: "degradation",
            svg_body: r##"  <polygon id="shape_000" points="256,104 388,180 388,332 256,408 124,332 124,180" fill="#0891b2"/>"##,
            palette: &["#0891b2"],
            fill: Some("#0891b2"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-noise-circle",
            title: "Noisy Circle Degradation",
            primitive_kind: "circle",
            family: "degradation",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#c2410c"/>"##,
            palette: &["#c2410c"],
            fill: Some("#c2410c"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-noise-polygon",
            title: "Noisy Polygon Degradation",
            primitive_kind: "polygon",
            family: "degradation",
            svg_body: r##"  <polygon id="shape_000" points="256,104 388,180 388,332 256,408 124,332 124,180" fill="#c026d3"/>"##,
            palette: &["#c026d3"],
            fill: Some("#c026d3"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-noise-ellipse",
            title: "Noisy Ellipse Degradation",
            primitive_kind: "ellipse",
            family: "degradation",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#b45309"/>"##,
            palette: &["#b45309"],
            fill: Some("#b45309"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-noise-rectangle",
            title: "Noisy Rectangle Degradation",
            primitive_kind: "rectangle",
            family: "degradation",
            svg_body: r##"  <rect id="shape_000" x="132" y="160" width="248" height="192" fill="#be185d"/>"##,
            palette: &["#be185d"],
            fill: Some("#be185d"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-palette-circle",
            title: "Palette-Reduced Circle Degradation",
            primitive_kind: "circle",
            family: "degradation",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#2e7d32"/>"##,
            palette: &["#2e7d32"],
            fill: Some("#2e7d32"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-palette-ellipse",
            title: "Palette-Reduced Ellipse Degradation",
            primitive_kind: "ellipse",
            family: "degradation",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#2e7d32"/>"##,
            palette: &["#2e7d32"],
            fill: Some("#2e7d32"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-palette-rectangle",
            title: "Palette-Reduced Rectangle Degradation",
            primitive_kind: "rectangle",
            family: "degradation",
            svg_body: r##"  <rect id="shape_000" x="132" y="160" width="248" height="192" fill="#15803d"/>"##,
            palette: &["#15803d"],
            fill: Some("#15803d"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "degradation-palette-polygon",
            title: "Palette-Reduced Polygon Degradation",
            primitive_kind: "polygon",
            family: "degradation",
            svg_body: r##"  <polygon id="shape_000" points="256,104 388,180 388,332 256,408 124,332 124,180" fill="#15803d"/>"##,
            palette: &["#15803d"],
            fill: Some("#15803d"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-deferred",
            title: "Deferred Linear Gradient Material",
            primitive_kind: "deferred_gradient_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="112" y1="0" x2="400" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="112" y="152" width="288" height="208" fill="url(#gradient_000)"/>"##,
            palette: &["#1f6feb", "#bf3989"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-foreground-rectangle",
            title: "Linear Gradient Material With Foreground Rectangle",
            primitive_kind: "deferred_gradient_foreground_rectangle_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="96" y1="0" x2="416" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="96" y="128" width="320" height="256" fill="url(#gradient_000)"/>
  <rect id="shape_001" x="200" y="216" width="112" height="80" fill="#ffffff"/>"##,
            palette: &["#1f6feb", "#bf3989", "#ffffff"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-foreground-circle",
            title: "Linear Gradient Material With Foreground Circle",
            primitive_kind: "deferred_gradient_foreground_circle_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="96" y1="0" x2="416" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="96" y="128" width="320" height="256" fill="url(#gradient_000)"/>
  <circle id="shape_001" cx="256" cy="256" r="56" fill="#ffffff"/>"##,
            palette: &["#1f6feb", "#bf3989", "#ffffff"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-foreground-ellipse",
            title: "Linear Gradient Material With Foreground Ellipse",
            primitive_kind: "deferred_gradient_foreground_ellipse_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="96" y1="0" x2="416" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="96" y="128" width="320" height="256" fill="url(#gradient_000)"/>
  <ellipse id="shape_001" cx="256" cy="256" rx="72" ry="44" fill="#ffffff"/>"##,
            palette: &["#1f6feb", "#bf3989", "#ffffff"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-foreground-two-circles",
            title: "Linear Gradient Material With Two Foreground Circles",
            primitive_kind: "deferred_gradient_foreground_two_circles_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="96" y1="0" x2="416" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="96" y="128" width="320" height="256" fill="url(#gradient_000)"/>
  <circle id="shape_001" cx="216" cy="256" r="36" fill="#ffffff"/>
  <circle id="shape_002" cx="296" cy="256" r="36" fill="#ffffff"/>"##,
            palette: &["#1f6feb", "#bf3989", "#ffffff"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-linear-gradient-foreground-colored-circle",
            title: "Linear Gradient Material With Colored Foreground Circle",
            primitive_kind: "deferred_gradient_foreground_colored_circle_material",
            family: "material",
            svg_body: r##"  <defs>
    <linearGradient id="gradient_000" x1="96" y1="0" x2="416" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </linearGradient>
  </defs>
  <rect id="shape_000" x="96" y="128" width="320" height="256" fill="url(#gradient_000)"/>
  <circle id="shape_001" cx="256" cy="256" r="56" fill="#f59e0b"/>"##,
            palette: &["#1f6feb", "#bf3989", "#f59e0b"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-radial-gradient-deferred",
            title: "Deferred Radial Gradient Material",
            primitive_kind: "deferred_gradient_material",
            family: "material",
            svg_body: r##"  <defs>
    <radialGradient id="gradient_000" cx="50%" cy="50%" r="70%">
      <stop offset="0%" stop-color="#1f6feb"/>
      <stop offset="100%" stop-color="#bf3989"/>
    </radialGradient>
  </defs>
  <rect id="shape_000" x="112" y="112" width="288" height="288" fill="url(#gradient_000)"/>"##,
            palette: &["#1f6feb", "#bf3989"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-raster-island-deferred",
            title: "Deferred Raster Island Material",
            primitive_kind: "deferred_raster_island_material",
            family: "material",
            svg_body: "",
            palette: &["#1f6feb", "#bf3989", "#2da44e", "#fb8500"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-soft-shadow-deferred",
            title: "Deferred Soft Shadow Material",
            primitive_kind: "deferred_shadow_material",
            family: "material",
            svg_body: r##"  <defs>
    <radialGradient id="shadow_000" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#000000" stop-opacity="0.28"/>
      <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <ellipse id="shape_000" cx="272" cy="320" rx="176" ry="72" fill="url(#shadow_000)"/>
  <rect id="shape_001" x="144" y="176" width="224" height="136" rx="24" fill="#1f6feb"/>"##,
            palette: &["#000000", "#1f6feb"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "material-transparency-deferred",
            title: "Deferred Transparency Material",
            primitive_kind: "deferred_transparency_material",
            family: "material",
            svg_body: r##"  <rect id="shape_000" x="128" y="136" width="256" height="240" rx="48" fill="#16a34a" fill-opacity="0.48"/>"##,
            palette: &["#16a34a"],
            fill: None,
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "lettering-counter-bars",
            title: "Pseudo Word Counter Bars",
            primitive_kind: "lettering_counter_mark",
            family: "lettering",
            svg_body: r##"  <path id="shape_000" fill="#24292f" fill-rule="evenodd" d="M80 176 H144 V328 H80 Z M112 220 A28 28 0 1 0 112 276 A28 28 0 1 0 112 220 Z"/>
  <rect id="shape_001" x="184" y="208" width="32" height="120" fill="#24292f"/>
  <rect id="shape_002" x="240" y="176" width="28" height="152" fill="#24292f"/>
  <rect id="shape_003" x="292" y="232" width="56" height="96" fill="#24292f"/>
  <rect id="shape_004" x="376" y="192" width="40" height="136" fill="#24292f"/>"##,
            palette: &["#24292f", "#24292f", "#24292f", "#24292f", "#24292f"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "lettering-pseudo-word-bars",
            title: "Pseudo Word Bars",
            primitive_kind: "lettering_like_mark",
            family: "lettering",
            svg_body: r##"  <rect id="shape_000" x="88" y="184" width="32" height="144" fill="#24292f"/>
  <rect id="shape_001" x="136" y="232" width="48" height="96" fill="#24292f"/>
  <rect id="shape_002" x="204" y="176" width="28" height="152" fill="#24292f"/>
  <rect id="shape_003" x="252" y="208" width="64" height="120" fill="#24292f"/>
  <rect id="shape_004" x="336" y="192" width="40" height="136" fill="#24292f"/>"##,
            palette: &["#24292f", "#24292f", "#24292f", "#24292f", "#24292f"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "lettering-icon-wordmark-bars",
            title: "Icon Wordmark Bars",
            primitive_kind: "icon_wordmark_mark",
            family: "lettering",
            svg_body: r##"  <circle id="shape_000" cx="104" cy="256" r="48" fill="#0969da"/>
  <rect id="shape_001" x="184" y="184" width="32" height="152" fill="#24292f"/>
  <rect id="shape_002" x="232" y="232" width="48" height="104" fill="#24292f"/>
  <rect id="shape_003" x="300" y="176" width="28" height="160" fill="#24292f"/>
  <rect id="shape_004" x="348" y="208" width="64" height="128" fill="#24292f"/>
  <rect id="shape_005" x="432" y="192" width="40" height="144" fill="#24292f"/>"##,
            palette: &[
                "#0969da", "#24292f", "#24292f", "#24292f", "#24292f", "#24292f",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-nova-bau-segments",
            title: "Synthetic Logotype Nova Bau Segments",
            primitive_kind: "lettering_like_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="64" y="184" width="18" height="144" fill="#24292f"/>
  <rect id="shape_001" x="94" y="196" width="18" height="120" fill="#24292f"/>
  <rect id="shape_002" x="124" y="184" width="18" height="144" fill="#24292f"/>
  <rect id="shape_003" x="174" y="184" width="74" height="18" fill="#24292f"/>
  <rect id="shape_004" x="164" y="216" width="18" height="80" fill="#24292f"/>
  <rect id="shape_005" x="240" y="216" width="18" height="80" fill="#24292f"/>
  <rect id="shape_006" x="174" y="310" width="74" height="18" fill="#24292f"/>
  <rect id="shape_007" x="286" y="184" width="18" height="104" fill="#24292f"/>
  <rect id="shape_008" x="320" y="224" width="18" height="104" fill="#24292f"/>
  <rect id="shape_009" x="374" y="184" width="18" height="144" fill="#24292f"/>
  <rect id="shape_010" x="426" y="184" width="18" height="144" fill="#24292f"/>
  <rect id="shape_011" x="396" y="184" width="28" height="18" fill="#24292f"/>
  <rect id="shape_012" x="396" y="252" width="28" height="18" fill="#24292f"/>"##,
            palette: &["#24292f"],
            fill: None,
            stroke: None,
            connected_components: 13,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-hafen-werk-segments",
            title: "Synthetic Logotype Hafen Werk Segments",
            primitive_kind: "lettering_like_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="56" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_001" x="112" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_002" x="82" y="244" width="22" height="18" fill="#12343b"/>
  <rect id="shape_003" x="158" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_004" x="210" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_005" x="180" y="176" width="28" height="18" fill="#12343b"/>
  <rect id="shape_006" x="180" y="244" width="28" height="18" fill="#12343b"/>
  <rect id="shape_007" x="256" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_008" x="286" y="176" width="70" height="18" fill="#12343b"/>
  <rect id="shape_009" x="286" y="244" width="52" height="18" fill="#12343b"/>
  <rect id="shape_010" x="286" y="310" width="70" height="18" fill="#12343b"/>
  <rect id="shape_011" x="384" y="176" width="18" height="152" fill="#12343b"/>
  <rect id="shape_012" x="414" y="194" width="18" height="116" fill="#12343b"/>
  <rect id="shape_013" x="444" y="176" width="18" height="152" fill="#12343b"/>"##,
            palette: &["#12343b"],
            fill: None,
            stroke: None,
            connected_components: 14,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-mira-dental-icon-wordmark",
            title: "Synthetic Logo Mira Dental Icon Wordmark",
            primitive_kind: "icon_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <circle id="shape_000" cx="84" cy="256" r="42" fill="#0e7490"/>
  <rect id="shape_001" x="156" y="184" width="18" height="144" fill="#172033"/>
  <rect id="shape_002" x="190" y="208" width="18" height="96" fill="#172033"/>
  <rect id="shape_003" x="224" y="184" width="18" height="144" fill="#172033"/>
  <rect id="shape_004" x="278" y="184" width="18" height="144" fill="#172033"/>
  <rect id="shape_005" x="312" y="184" width="56" height="18" fill="#172033"/>
  <rect id="shape_006" x="312" y="246" width="44" height="18" fill="#172033"/>
  <rect id="shape_007" x="396" y="184" width="18" height="144" fill="#172033"/>
  <rect id="shape_008" x="448" y="184" width="18" height="144" fill="#172033"/>
  <rect id="shape_009" x="420" y="184" width="26" height="18" fill="#172033"/>
  <rect id="shape_010" x="420" y="252" width="26" height="18" fill="#172033"/>"##,
            palette: &["#0e7490", "#172033"],
            fill: None,
            stroke: None,
            connected_components: 11,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-atelier-arc-icon-wordmark",
            title: "Synthetic Logo Atelier Arc Icon Wordmark",
            primitive_kind: "icon_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <circle id="shape_000" cx="92" cy="256" r="44" fill="#7c2d12"/>
  <rect id="shape_001" x="164" y="184" width="18" height="144" fill="#1f2937"/>
  <rect id="shape_002" x="216" y="184" width="18" height="144" fill="#1f2937"/>
  <rect id="shape_003" x="186" y="184" width="28" height="18" fill="#1f2937"/>
  <rect id="shape_004" x="186" y="252" width="28" height="18" fill="#1f2937"/>
  <rect id="shape_005" x="270" y="184" width="18" height="144" fill="#1f2937"/>
  <rect id="shape_006" x="300" y="184" width="60" height="18" fill="#1f2937"/>
  <rect id="shape_007" x="300" y="246" width="44" height="18" fill="#1f2937"/>
  <rect id="shape_008" x="390" y="184" width="18" height="144" fill="#1f2937"/>
  <rect id="shape_009" x="442" y="184" width="18" height="144" fill="#1f2937"/>
  <rect id="shape_010" x="412" y="184" width="28" height="18" fill="#1f2937"/>
  <rect id="shape_011" x="412" y="310" width="28" height="18" fill="#1f2937"/>"##,
            palette: &["#7c2d12", "#1f2937"],
            fill: None,
            stroke: None,
            connected_components: 12,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-karo-form-icon-mixed-wordmark",
            title: "Synthetic Logo Karo Form Icon Mixed Wordmark",
            primitive_kind: "icon_mixed_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <circle id="shape_000" cx="78" cy="256" r="42" fill="#2563eb"/>
  <path id="shape_001" fill="#17202a" d="M150 328 L166 184 L202 184 L220 328 Z"/>
  <path id="shape_002" fill="#17202a" fill-rule="evenodd" d="M248 198 H318 V328 H248 Z M283 241 A22 22 0 1 0 283 285 A22 22 0 1 0 283 241 Z"/>
  <path id="shape_003" fill="#17202a" d="M348 328 L372 214 L416 214 L448 328 Z"/>
  <rect id="shape_004" x="474" y="188" width="30" height="140" rx="15" fill="#17202a"/>"##,
            palette: &["#2563eb", "#17202a", "#17202a", "#17202a", "#17202a"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-sera-studio-icon-counter-wordmark",
            title: "Synthetic Logo Sera Studio Icon Counter Wordmark",
            primitive_kind: "icon_counter_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <ellipse id="shape_000" cx="55" cy="256" rx="40" ry="32" fill="#be185d"/>
  <rect id="shape_001" x="116" y="182" width="30" height="146" rx="15" fill="#111827"/>
  <path id="shape_002" fill="#111827" fill-rule="evenodd" d="M170 198 H228 V328 H170 Z M199 243 A20 20 0 1 0 199 283 A20 20 0 1 0 199 243 Z"/>
  <path id="shape_003" fill="#111827" d="M250 328 L276 214 L322 214 L352 328 Z"/>
  <path id="shape_004" fill="#111827" fill-rule="evenodd" d="M370 188 H426 V328 H370 Z M398 236 A19 19 0 1 0 398 274 A19 19 0 1 0 398 236 Z"/>
  <ellipse id="shape_005" cx="458" cy="260" rx="22" ry="68" fill="#111827"/>
  <rect id="shape_006" x="486" y="188" width="20" height="140" rx="10" fill="#111827"/>"##,
            palette: &[
                "#be185d", "#111827", "#111827", "#111827", "#111827", "#111827", "#111827",
            ],
            fill: None,
            stroke: None,
            connected_components: 7,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-nori-bank-icon-multicolor-wordmark",
            title: "Synthetic Logo Nori Bank Icon Multicolor Wordmark",
            primitive_kind: "icon_multicolor_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <ellipse id="shape_000" cx="54" cy="256" rx="38" ry="34" fill="#2563eb"/>
  <rect id="shape_001" x="116" y="188" width="26" height="140" rx="13" fill="#111827"/>
  <path id="shape_002" fill="#111827" fill-rule="evenodd" d="M164 198 H222 V328 H164 Z M193 241 A20 20 0 1 0 193 281 A20 20 0 1 0 193 241 Z"/>
  <path id="shape_003" fill="#111827" d="M246 328 L270 214 L314 214 L344 328 Z"/>
  <rect id="shape_004" x="354" y="188" width="30" height="140" rx="15" fill="#111827"/>
  <rect id="shape_005" x="398" y="228" width="14" height="100" fill="#059669"/>
  <ellipse id="shape_006" cx="436" cy="258" rx="18" ry="70" fill="#059669"/>
  <path id="shape_007" fill="#059669" d="M462 328 L472 230 L484 230 L490 328 Z"/>
  <rect id="shape_008" x="496" y="208" width="16" height="120" rx="8" fill="#059669"/>"##,
            palette: &[
                "#2563eb", "#111827", "#111827", "#111827", "#111827", "#059669", "#059669",
                "#059669", "#059669",
            ],
            fill: None,
            stroke: None,
            connected_components: 9,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logo-liora-salon-icon-curved-wordmark",
            title: "Synthetic Logo Liora Salon Icon Curved Wordmark",
            primitive_kind: "icon_curved_wordmark_mark",
            family: "synthetic-logo",
            svg_body: r##"  <circle id="shape_000" cx="58" cy="256" r="34" fill="#14b8a6"/>
  <rect id="shape_001" x="126" y="176" width="32" height="152" rx="16" fill="#1f2937"/>
  <path id="shape_002" fill="#1f2937" fill-rule="evenodd" d="M182 176 H254 V328 H182 Z M218 224 A28 28 0 1 0 218 280 A28 28 0 1 0 218 224 Z"/>
  <ellipse id="shape_003" cx="308" cy="252" rx="28" ry="76" fill="#1f2937"/>
  <rect id="shape_004" x="364" y="188" width="48" height="140" rx="24" fill="#1f2937"/>
  <rect id="shape_005" x="442" y="176" width="40" height="152" rx="20" fill="#1f2937"/>"##,
            palette: &[
                "#14b8a6", "#1f2937", "#1f2937", "#1f2937", "#1f2937", "#1f2937",
            ],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-porto-works-multicolor-wordmark",
            title: "Synthetic Logotype Porto Works Multicolor Wordmark",
            primitive_kind: "lettering_multicolor_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="188" width="28" height="140" rx="14" fill="#111827"/>
  <path id="shape_001" fill="#111827" fill-rule="evenodd" d="M98 198 H154 V328 H98 Z M126 241 A20 20 0 1 0 126 281 A20 20 0 1 0 126 241 Z"/>
  <path id="shape_002" fill="#111827" d="M184 328 L210 214 L252 214 L282 328 Z"/>
  <rect id="shape_003" x="314" y="188" width="34" height="140" rx="17" fill="#111827"/>
  <rect id="shape_004" x="366" y="228" width="22" height="100" fill="#0ea5e9"/>
  <ellipse id="shape_005" cx="416" cy="258" rx="22" ry="70" fill="#0ea5e9"/>
  <path id="shape_006" fill="#0ea5e9" d="M448 328 L464 230 L486 230 L492 328 Z"/>
  <rect id="shape_007" x="496" y="208" width="16" height="120" rx="8" fill="#0ea5e9"/>"##,
            palette: &[
                "#111827", "#111827", "#111827", "#111827", "#0ea5e9", "#0ea5e9", "#0ea5e9",
                "#0ea5e9",
            ],
            fill: None,
            stroke: None,
            connected_components: 8,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-arcus-studio-tricolor-wordmark",
            title: "Synthetic Logotype Arcus Studio Tricolor Wordmark",
            primitive_kind: "lettering_tricolor_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="32" y="188" width="16" height="140" rx="8" fill="#111827"/>
  <rect id="shape_001" x="62" y="228" width="14" height="100" fill="#0ea5e9"/>
  <rect id="shape_002" x="94" y="208" width="18" height="120" rx="9" fill="#be185d"/>
  <path id="shape_003" fill="#111827" fill-rule="evenodd" d="M130 198 H164 V328 H130 Z M147 241 A16 16 0 1 0 147 273 A16 16 0 1 0 147 241 Z"/>
  <ellipse id="shape_004" cx="188" cy="258" rx="12" ry="70" fill="#0ea5e9"/>
  <ellipse id="shape_005" cx="234" cy="260" rx="16" ry="68" fill="#be185d"/>
  <path id="shape_006" fill="#111827" d="M268 328 L280 222 L296 222 L306 328 Z"/>
  <path id="shape_007" fill="#0ea5e9" d="M314 328 L324 232 L338 232 L346 328 Z"/>
  <path id="shape_008" fill="#be185d" d="M356 328 L370 218 L386 218 L400 328 Z"/>
  <rect id="shape_009" x="414" y="188" width="18" height="140" rx="9" fill="#111827"/>
  <rect id="shape_010" x="446" y="210" width="18" height="118" rx="9" fill="#0ea5e9"/>
  <ellipse id="shape_011" cx="490" cy="260" rx="12" ry="68" fill="#be185d"/>"##,
            palette: &[
                "#111827", "#0ea5e9", "#be185d", "#111827", "#0ea5e9", "#be185d", "#111827",
                "#0ea5e9", "#be185d", "#111827", "#0ea5e9", "#be185d",
            ],
            fill: None,
            stroke: None,
            connected_components: 12,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-luna-salon-contrast-wordmark",
            title: "Synthetic Logotype Luna Salon Contrast Wordmark",
            primitive_kind: "lettering_contrast_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="36" y="176" width="34" height="152" rx="17" fill="#581c87"/>
  <path id="shape_001" fill="#581c87" fill-rule="evenodd" d="M92 198 H150 V328 H92 Z M121 241 A20 20 0 1 0 121 281 A20 20 0 1 0 121 241 Z"/>
  <ellipse id="shape_002" cx="184" cy="260" rx="18" ry="68" fill="#581c87"/>
  <path id="shape_003" fill="#581c87" d="M224 328 L246 196 L276 196 L296 328 Z"/>
  <rect id="shape_004" x="318" y="232" width="40" height="96" rx="20" fill="#581c87"/>
  <path id="shape_005" fill="#581c87" fill-rule="evenodd" d="M380 188 H430 V328 H380 Z M405 236 A18 18 0 1 0 405 272 A18 18 0 1 0 405 236 Z"/>
  <path id="shape_006" fill="#581c87" d="M444 328 L458 234 L480 234 L492 328 Z"/>
  <rect id="shape_007" x="494" y="206" width="18" height="122" rx="9" fill="#581c87"/>"##,
            palette: &["#581c87"],
            fill: None,
            stroke: None,
            connected_components: 8,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-sora-craft-slot-counter-wordmark",
            title: "Synthetic Logotype Sora Craft Slot Counter Wordmark",
            primitive_kind: "lettering_slot_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="36" y="184" width="28" height="144" rx="14" fill="#0f172a"/>
  <path id="shape_001" fill="#0f172a" fill-rule="evenodd" d="M96 188 H158 V328 H96 Z M103 253 H151 V263 H103 Z"/>
  <path id="shape_002" fill="#0f172a" d="M188 328 L214 206 L250 206 L282 328 Z"/>
  <path id="shape_003" fill="#0f172a" fill-rule="evenodd" d="M318 204 H376 V328 H318 Z M323 262 H371 V272 H323 Z"/>
  <ellipse id="shape_004" cx="422" cy="260" rx="20" ry="68" fill="#0f172a"/>
  <rect id="shape_005" x="474" y="224" width="28" height="104" rx="14" fill="#0f172a"/>"##,
            palette: &["#0f172a"],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-varo-craft-variable-spacing-wordmark",
            title: "Synthetic Logotype Varo Craft Variable Spacing Wordmark",
            primitive_kind: "lettering_variable_spacing_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#064e3b"/>
  <path id="shape_001" fill="#064e3b" fill-rule="evenodd" d="M106 198 H166 V328 H106 Z M136 242 A20 20 0 1 0 136 282 A20 20 0 1 0 136 242 Z"/>
  <path id="shape_002" fill="#064e3b" d="M190 328 L218 206 L254 206 L282 328 Z"/>
  <ellipse id="shape_003" cx="318" cy="260" rx="22" ry="68" fill="#064e3b"/>
  <rect id="shape_004" x="398" y="226" width="46" height="102" rx="23" fill="#064e3b"/>"##,
            palette: &["#064e3b"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-lumo-bank-rounded-counter-wordmark",
            title: "Synthetic Logotype Lumo Bank Rounded Counter Wordmark",
            primitive_kind: "lettering_rounded_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#1e40af"/>
  <path id="shape_001" fill="#1e40af" fill-rule="evenodd" d="M106 198 H166 V328 H106 Z M132 236 H140 A10 10 0 0 1 150 246 V278 A10 10 0 0 1 140 288 H132 A10 10 0 0 1 122 278 V246 A10 10 0 0 1 132 236 Z"/>
  <path id="shape_002" fill="#1e40af" d="M190 328 L218 206 L254 206 L282 328 Z"/>
  <ellipse id="shape_003" cx="318" cy="260" rx="22" ry="68" fill="#1e40af"/>
  <rect id="shape_004" x="398" y="226" width="46" height="102" rx="23" fill="#1e40af"/>"##,
            palette: &["#1e40af"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-kova-bank-polygon-counter-wordmark",
            title: "Synthetic Logotype Kova Bank Polygon Counter Wordmark",
            primitive_kind: "lettering_polygon_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#0e3f6b"/>
  <path id="shape_001" fill="#0e3f6b" fill-rule="evenodd" d="M106 198 H166 V328 H106 Z M136 232 L154 263 L136 294 L118 263 Z"/>
  <path id="shape_002" fill="#0e3f6b" d="M190 328 L218 206 L254 206 L282 328 Z"/>
  <ellipse id="shape_003" cx="318" cy="260" rx="22" ry="68" fill="#0e3f6b"/>
  <rect id="shape_004" x="398" y="226" width="46" height="102" rx="23" fill="#0e3f6b"/>"##,
            palette: &["#0e3f6b"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-vela-optic-ellipse-counter-wordmark",
            title: "Synthetic Logotype Vela Optic Ellipse Counter Wordmark",
            primitive_kind: "lettering_ellipse_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#155e75"/>
  <path id="shape_001" fill="#155e75" fill-rule="evenodd" d="M106 198 H166 V328 H106 Z M150 263 A14 32 0 1 0 122 263 A14 32 0 1 0 150 263 Z"/>
  <path id="shape_002" fill="#155e75" d="M190 328 L218 206 L254 206 L282 328 Z"/>
  <ellipse id="shape_003" cx="318" cy="260" rx="22" ry="68" fill="#155e75"/>
  <rect id="shape_004" x="398" y="226" width="46" height="102" rx="23" fill="#155e75"/>"##,
            palette: &["#155e75"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-nova-craft-mixed-counter-wordmark",
            title: "Synthetic Logotype Nova Craft Mixed Counter Wordmark",
            primitive_kind: "lettering_mixed_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#3b2f2f"/>
  <path id="shape_001" fill="#3b2f2f" fill-rule="evenodd" d="M106 198 H176 V328 H106 Z M118 224 H138 V248 H118 Z M164 282 A12 24 0 1 0 140 282 A12 24 0 1 0 164 282 Z"/>
  <path id="shape_002" fill="#3b2f2f" d="M202 328 L230 206 L266 206 L294 328 Z"/>
  <ellipse id="shape_003" cx="332" cy="260" rx="22" ry="68" fill="#3b2f2f"/>
  <rect id="shape_004" x="412" y="226" width="46" height="102" rx="23" fill="#3b2f2f"/>"##,
            palette: &["#3b2f2f"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 2,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-karo-craft-cross-counter-wordmark",
            title: "Synthetic Logotype Karo Craft Cross Counter Wordmark",
            primitive_kind: "lettering_cross_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#2f2a50"/>
  <path id="shape_001" fill="#2f2a50" fill-rule="evenodd" d="M106 198 H176 V328 H106 Z M132 240 H150 V254 H164 V272 H150 V286 H132 V272 H118 V254 H132 Z"/>
  <path id="shape_002" fill="#2f2a50" d="M202 328 L230 206 L266 206 L294 328 Z"/>
  <ellipse id="shape_003" cx="332" cy="260" rx="22" ry="68" fill="#2f2a50"/>
  <rect id="shape_004" x="412" y="226" width="46" height="102" rx="23" fill="#2f2a50"/>"##,
            palette: &["#2f2a50"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-aster-bank-star-counter-wordmark",
            title: "Synthetic Logotype Aster Bank Star Counter Wordmark",
            primitive_kind: "lettering_star_counter_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#4c1d95"/>
  <path id="shape_001" fill="#4c1d95" fill-rule="evenodd" d="M96 198 H188 V328 H96 Z M142 224 L150 248 L174 249 L155 264 L162 288 L142 274 L122 288 L129 264 L110 249 L134 248 Z"/>
  <path id="shape_002" fill="#4c1d95" d="M214 328 L242 206 L278 206 L306 328 Z"/>
  <ellipse id="shape_003" cx="344" cy="260" rx="22" ry="68" fill="#4c1d95"/>
  <rect id="shape_004" x="424" y="226" width="46" height="102" rx="23" fill="#4c1d95"/>"##,
            palette: &["#4c1d95"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-mira-salon-lobe-bridge-wordmark",
            title: "Synthetic Logotype Mira Salon Lobe Bridge Wordmark",
            primitive_kind: "lettering_lobe_bridge_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#7c2d12"/>
  <path id="shape_001" fill="#7c2d12" d="M84 260 C84 222 100 192 118 192 C136 192 152 222 152 246 H178 C178 222 194 192 212 192 C230 192 246 222 246 260 C246 298 230 328 212 328 C194 328 178 298 178 274 H152 C152 298 136 328 118 328 C100 328 84 298 84 260 Z"/>
  <path id="shape_002" fill="#7c2d12" d="M270 328 L298 206 L334 206 L366 328 Z"/>
  <ellipse id="shape_003" cx="408" cy="260" rx="22" ry="68" fill="#7c2d12"/>
  <rect id="shape_004" x="456" y="226" width="46" height="102" rx="23" fill="#7c2d12"/>"##,
            palette: &["#7c2d12"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-taro-craft-stacked-wordmark",
            title: "Synthetic Logotype Taro Craft Stacked Wordmark",
            primitive_kind: "lettering_stacked_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="48" y="92" width="28" height="122" rx="14" fill="#0c4a6e"/>
  <ellipse id="shape_001" cx="132" cy="160" rx="22" ry="54" fill="#0c4a6e"/>
  <path id="shape_002" fill="#0c4a6e" d="M190 214 L214 106 L252 106 L276 214 Z"/>
  <rect id="shape_003" x="304" y="124" width="36" height="90" rx="18" fill="#0c4a6e"/>
  <rect id="shape_004" x="52" y="296" width="34" height="124" rx="17" fill="#0c4a6e"/>
  <path id="shape_005" fill="#0c4a6e" d="M124 420 L148 292 L188 292 L214 420 Z"/>
  <ellipse id="shape_006" cx="274" cy="354" rx="24" ry="66" fill="#0c4a6e"/>
  <rect id="shape_007" x="330" y="312" width="38" height="108" rx="19" fill="#0c4a6e"/>"##,
            palette: &["#0c4a6e"],
            fill: None,
            stroke: None,
            connected_components: 8,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-vela-salon-accent-wordmark",
            title: "Synthetic Logotype Vela Salon Accent Wordmark",
            primitive_kind: "lettering_accent_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#7c2d12"/>
  <path id="shape_001" fill="#7c2d12" fill-rule="evenodd" d="M98 198 H156 V328 H98 Z M127 241 A20 20 0 1 0 127 281 A20 20 0 1 0 127 241 Z"/>
  <path id="shape_002" fill="#7c2d12" d="M190 328 L218 214 L260 214 L290 328 Z"/>
  <ellipse id="shape_003" cx="330" cy="258" rx="22" ry="70" fill="#7c2d12"/>
  <rect id="shape_004" x="378" y="206" width="42" height="122" rx="21" fill="#7c2d12"/>
  <path id="shape_005" fill="#7c2d12" d="M384 154 L398 138 L414 154 L398 170 Z"/>"##,
            palette: &["#7c2d12"],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-mira-salon-multi-accent-wordmark",
            title: "Synthetic Logotype Mira Salon Multi Accent Wordmark",
            primitive_kind: "lettering_multi_accent_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#6d214f"/>
  <path id="shape_001" fill="#6d214f" fill-rule="evenodd" d="M98 198 H156 V328 H98 Z M127 241 A20 20 0 1 0 127 281 A20 20 0 1 0 127 241 Z"/>
  <path id="shape_002" fill="#6d214f" d="M190 328 L218 214 L260 214 L290 328 Z"/>
  <ellipse id="shape_003" cx="330" cy="258" rx="22" ry="70" fill="#6d214f"/>
  <rect id="shape_004" x="378" y="206" width="42" height="122" rx="21" fill="#6d214f"/>
  <ellipse id="shape_005" cx="128" cy="154" rx="11" ry="10" fill="#6d214f"/>
  <ellipse id="shape_006" cx="398" cy="154" rx="11" ry="10" fill="#6d214f"/>"##,
            palette: &["#6d214f"],
            fill: None,
            stroke: None,
            connected_components: 7,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-nara-salon-mixed-accent-wordmark",
            title: "Synthetic Logotype Nara Salon Mixed Accent Wordmark",
            primitive_kind: "lettering_mixed_accent_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="42" y="184" width="28" height="144" rx="14" fill="#7e2d12"/>
  <path id="shape_001" fill="#7e2d12" fill-rule="evenodd" d="M98 198 H156 V328 H98 Z M127 241 A20 20 0 1 0 127 281 A20 20 0 1 0 127 241 Z"/>
  <path id="shape_002" fill="#7e2d12" d="M190 328 L218 214 L260 214 L290 328 Z"/>
  <ellipse id="shape_003" cx="330" cy="258" rx="22" ry="70" fill="#7e2d12"/>
  <rect id="shape_004" x="378" y="206" width="42" height="122" rx="21" fill="#7e2d12"/>
  <ellipse id="shape_005" cx="128" cy="154" rx="11" ry="10" fill="#7e2d12"/>
  <path id="shape_006" fill="#7e2d12" d="M384 154 L398 138 L414 154 L398 170 Z"/>"##,
            palette: &["#7e2d12"],
            fill: None,
            stroke: None,
            connected_components: 7,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-liora-curved-wordmark",
            title: "Synthetic Logotype Liora Curved Wordmark",
            primitive_kind: "lettering_curved_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="56" y="176" width="32" height="152" rx="16" fill="#1f2937"/>
  <path id="shape_001" fill="#1f2937" fill-rule="evenodd" d="M112 176 H184 V328 H112 Z M148 224 A28 28 0 1 0 148 280 A28 28 0 1 0 148 224 Z"/>
  <ellipse id="shape_002" cx="238" cy="252" rx="28" ry="76" fill="#1f2937"/>
  <rect id="shape_003" x="294" y="188" width="48" height="140" rx="24" fill="#1f2937"/>
  <rect id="shape_004" x="372" y="176" width="40" height="152" rx="20" fill="#1f2937"/>"##,
            palette: &["#1f2937"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-meren-mixed-wordmark",
            title: "Synthetic Logotype Meren Mixed Wordmark",
            primitive_kind: "lettering_mixed_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="54" y="160" width="34" height="168" fill="#111827"/>
  <path id="shape_001" fill="#111827" fill-rule="evenodd" d="M110 200 H182 V328 H110 Z M146 240 A24 24 0 1 0 146 288 A24 24 0 1 0 146 240 Z"/>
  <path id="shape_002" fill="#111827" d="M200 328 L232 200 L264 328 Z"/>
  <rect id="shape_003" x="292" y="190" width="46" height="138" rx="23" fill="#111827"/>
  <ellipse id="shape_004" cx="378" cy="264" rx="26" ry="64" fill="#111827"/>
  <rect id="shape_005" x="432" y="236" width="28" height="92" fill="#111827"/>"##,
            palette: &["#111827"],
            fill: None,
            stroke: None,
            connected_components: 6,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-soren-slanted-wordmark",
            title: "Synthetic Logotype Soren Slanted Wordmark",
            primitive_kind: "lettering_slanted_mark",
            family: "synthetic-logo",
            svg_body: r##"  <rect id="shape_000" x="52" y="172" width="30" height="156" fill="#1e293b"/>
  <path id="shape_001" fill="#1e293b" d="M116 328 L146 178 L186 178 L156 328 Z"/>
  <path id="shape_002" fill="#1e293b" d="M218 208 L258 184 L328 328 L282 328 Z"/>
  <path id="shape_003" fill="#1e293b" fill-rule="evenodd" d="M352 206 H422 V328 H352 Z M387 245 A22 22 0 1 0 387 289 A22 22 0 1 0 387 245 Z"/>
  <rect id="shape_004" x="452" y="244" width="28" height="84" fill="#1e293b"/>"##,
            palette: &["#1e293b"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "logotype-velin-tapered-wordmark",
            title: "Synthetic Logotype Velin Tapered Wordmark",
            primitive_kind: "lettering_tapered_mark",
            family: "synthetic-logo",
            svg_body: r##"  <path id="shape_000" fill="#0f4c5c" d="M54 328 L68 178 L104 178 L120 328 Z"/>
  <path id="shape_001" fill="#0f4c5c" fill-rule="evenodd" d="M148 198 H218 V328 H148 Z M183 241 A22 22 0 1 0 183 285 A22 22 0 1 0 183 241 Z"/>
  <path id="shape_002" fill="#0f4c5c" d="M246 328 L270 210 L318 210 L350 328 Z"/>
  <rect id="shape_003" x="380" y="186" width="48" height="142" rx="24" fill="#0f4c5c"/>
  <path id="shape_004" fill="#0f4c5c" d="M442 328 L462 238 L490 238 L494 328 Z"/>"##,
            palette: &["#0f4c5c"],
            fill: None,
            stroke: None,
            connected_components: 5,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-circle-solid",
            title: "Solid Circle",
            primitive_kind: "circle",
            family: "primitive",
            svg_body: r##"  <circle id="shape_000" cx="256" cy="256" r="144" fill="#1f6feb"/>"##,
            palette: &["#1f6feb"],
            fill: Some("#1f6feb"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-rectangle-solid",
            title: "Solid Rectangle",
            primitive_kind: "rectangle",
            family: "primitive",
            svg_body: r##"  <rect id="shape_000" x="128" y="144" width="256" height="224" fill="#d73a49"/>"##,
            palette: &["#d73a49"],
            fill: Some("#d73a49"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-ellipse-solid",
            title: "Solid Ellipse",
            primitive_kind: "ellipse",
            family: "primitive",
            svg_body: r##"  <ellipse id="shape_000" cx="256" cy="256" rx="168" ry="104" fill="#0969da"/>"##,
            palette: &["#0969da"],
            fill: Some("#0969da"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-rounded-rectangle-solid",
            title: "Solid Rounded Rectangle",
            primitive_kind: "rounded_rectangle",
            family: "primitive",
            svg_body: r##"  <rect id="shape_000" x="104" y="160" width="304" height="192" rx="48" ry="48" fill="#2da44e"/>"##,
            palette: &["#2da44e"],
            fill: Some("#2da44e"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-pill-solid",
            title: "Solid Pill",
            primitive_kind: "rounded_rectangle",
            family: "primitive",
            svg_body: r##"  <rect id="shape_000" x="80" y="192" width="352" height="128" rx="64" ry="64" fill="#8250df"/>"##,
            palette: &["#8250df"],
            fill: Some("#8250df"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-triangle-solid",
            title: "Solid Triangle",
            primitive_kind: "polygon",
            family: "primitive",
            svg_body: r##"  <polygon id="shape_000" points="256,96 416,400 96,400" fill="#bf3989"/>"##,
            palette: &["#bf3989"],
            fill: Some("#bf3989"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-pentagon-solid",
            title: "Solid Pentagon",
            primitive_kind: "polygon",
            family: "primitive",
            svg_body: r##"  <polygon id="shape_000" points="256,88 416,204 354,392 158,392 96,204" fill="#cf222e"/>"##,
            palette: &["#cf222e"],
            fill: Some("#cf222e"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-hexagon-solid",
            title: "Solid Hexagon",
            primitive_kind: "polygon",
            family: "primitive",
            svg_body: r##"  <polygon id="shape_000" points="256,88 400,172 400,340 256,424 112,340 112,172" fill="#6f42c1"/>"##,
            palette: &["#6f42c1"],
            fill: Some("#6f42c1"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-star-solid",
            title: "Solid Star",
            primitive_kind: "star",
            family: "primitive",
            svg_body: r##"  <polygon id="shape_000" points="256,72 300,196 432,198 326,276 364,400 256,326 148,400 186,276 80,198 212,196" fill="#fb8500"/>"##,
            palette: &["#fb8500"],
            fill: Some("#fb8500"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-rotated-rectangle-solid",
            title: "Solid Rotated Rectangle",
            primitive_kind: "rotated_rectangle",
            family: "primitive",
            svg_body: r##"  <rect id="shape_000" x="152" y="176" width="208" height="160" rx="0" ry="0" fill="#0a7f83" transform="rotate(-24 256 256)"/>"##,
            palette: &["#0a7f83"],
            fill: Some("#0a7f83"),
            stroke: None,
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "primitive-ring-cutout",
            title: "Ring Cutout",
            primitive_kind: "ring",
            family: "primitive",
            svg_body: r##"  <path id="shape_000" fill="#f59e0b" fill-rule="evenodd" d="M256 80a176 176 0 1 1 0 352 176 176 0 0 1 0-352Zm0 72a104 104 0 1 0 0 208 104 104 0 0 0 0-208Z"/>"##,
            palette: &["#f59e0b"],
            fill: Some("#f59e0b"),
            stroke: None,
            connected_components: 1,
            holes: 1,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-butt-cap",
            title: "Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M112 256 L400 256" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="butt"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-round-cap",
            title: "Diagonal Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 368 L368 144" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-butt-cap",
            title: "Diagonal Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 368 L368 144" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="butt"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-round-cap",
            title: "Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M112 256 L400 256" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-butt-cap",
            title: "Vertical Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 112 L256 400" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="butt"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-round-cap",
            title: "Vertical Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 112 L256 400" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-short-butt-cap",
            title: "Short Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 224 L384 224" fill="none" stroke="#8250df" stroke-width="32" stroke-linecap="butt"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-short-round-cap",
            title: "Short Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 192 L368 192" fill="none" stroke="#8250df" stroke-width="32" stroke-linecap="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-wide-butt-cap",
            title: "Wide Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M96 304 L416 304" fill="none" stroke="#bf3989" stroke-width="48" stroke-linecap="butt"/>"##,
            palette: &["#bf3989"],
            fill: None,
            stroke: Some("#bf3989"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-wide-round-cap",
            title: "Wide Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M104 336 L408 336" fill="none" stroke="#bf3989" stroke-width="48" stroke-linecap="round"/>"##,
            palette: &["#bf3989"],
            fill: None,
            stroke: Some("#bf3989"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-short-butt-cap",
            title: "Short Vertical Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M184 144 L184 368" fill="none" stroke="#1f883d" stroke-width="32" stroke-linecap="butt"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-short-round-cap",
            title: "Short Vertical Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M216 144 L216 368" fill="none" stroke="#1f883d" stroke-width="32" stroke-linecap="round"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-wide-butt-cap",
            title: "Wide Vertical Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M328 96 L328 416" fill="none" stroke="#d1242f" stroke-width="48" stroke-linecap="butt"/>"##,
            palette: &["#d1242f"],
            fill: None,
            stroke: Some("#d1242f"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-vertical-wide-round-cap",
            title: "Wide Vertical Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M368 104 L368 408" fill="none" stroke="#d1242f" stroke-width="48" stroke-linecap="round"/>"##,
            palette: &["#d1242f"],
            fill: None,
            stroke: Some("#d1242f"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-up-round-cap",
            title: "Upward Diagonal Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 144 L368 368" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-up-butt-cap",
            title: "Upward Diagonal Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 144 L368 368" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="butt"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-offset-round-cap",
            title: "Offset Diagonal Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M96 368 L320 144" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-offset-butt-cap",
            title: "Offset Diagonal Butt-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M96 368 L320 144" fill="none" stroke="#0969da" stroke-width="40" stroke-linecap="butt"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-line-diagonal-wide-round-cap",
            title: "Wide Diagonal Round-Capped Stroke Line",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 384 L384 128" fill="none" stroke="#bf3989" stroke-width="48" stroke-linecap="round"/>"##,
            palette: &["#bf3989"],
            fill: None,
            stroke: Some("#bf3989"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-semicircle-round-cap",
            title: "Semicircle Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 320 A112 112 0 0 1 368 320" fill="none" stroke="#0969da" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-inverted-semicircle-round-cap",
            title: "Inverted Semicircle Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 192 A112 112 0 0 0 368 192" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-left-semicircle-round-cap",
            title: "Left Semicircle Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 144 A112 112 0 0 0 256 368" fill="none" stroke="#cf222e" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#cf222e"],
            fill: None,
            stroke: Some("#cf222e"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-right-semicircle-round-cap",
            title: "Right Semicircle Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 144 A112 112 0 0 1 256 368" fill="none" stroke="#1a7f37" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#1a7f37"],
            fill: None,
            stroke: Some("#1a7f37"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-quarter-upper-right-round-cap",
            title: "Upper-Right Quarter Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 144 A112 112 0 0 1 368 256" fill="none" stroke="#0969da" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-quarter-upper-left-round-cap",
            title: "Upper-Left Quarter Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 144 A112 112 0 0 0 144 256" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-quarter-lower-right-round-cap",
            title: "Lower-Right Quarter Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 368 A112 112 0 0 0 368 256" fill="none" stroke="#1a7f37" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#1a7f37"],
            fill: None,
            stroke: Some("#1a7f37"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-arc-quarter-lower-left-round-cap",
            title: "Lower-Left Quarter Round-Capped Arc Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M256 368 A112 112 0 0 1 144 256" fill="none" stroke="#cf222e" stroke-width="36" stroke-linecap="round"/>"##,
            palette: &["#cf222e"],
            fill: None,
            stroke: Some("#cf222e"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-round-join",
            title: "Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 352 L256 128 L384 352" fill="none" stroke="#2da44e" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#2da44e"],
            fill: None,
            stroke: Some("#2da44e"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-inverted-round-join",
            title: "Inverted Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 160 L256 384 L384 160" fill="none" stroke="#2da44e" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#2da44e"],
            fill: None,
            stroke: Some("#2da44e"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-checkmark-round-join",
            title: "Checkmark Round-Join Stroke",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 288 L224 368 L384 144" fill="none" stroke="#0969da" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#0969da"],
            fill: None,
            stroke: Some("#0969da"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-l-round-join",
            title: "L-Shaped Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 144 L144 344 L368 344" fill="none" stroke="#1f883d" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-l-miter-join",
            title: "L-Shaped Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 144 L144 344 L368 344" fill="none" stroke="#1f883d" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-step-round-join",
            title: "Step Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 160 L256 160 L256 352 L384 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-step-miter-join",
            title: "Step Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 160 L256 160 L256 352 L384 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-mirrored-step-round-join",
            title: "Mirrored Step Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M384 160 L256 160 L256 352 L128 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-mirrored-step-miter-join",
            title: "Mirrored Step Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M384 160 L256 160 L256 352 L128 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-u-miter-join",
            title: "U-Shaped Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 160 L144 352 L368 352 L368 160" fill="none" stroke="#1f883d" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-c-miter-join",
            title: "C-Shaped Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M368 160 L144 160 L144 352 L368 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-mirrored-c-miter-join",
            title: "Mirrored C-Shaped Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 160 L368 160 L368 352 L144 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-inverted-u-miter-join",
            title: "Inverted U-Shaped Miter-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 352 L144 160 L368 160 L368 352" fill="none" stroke="#d1242f" stroke-width="36" stroke-linecap="butt" stroke-linejoin="miter"/>"##,
            palette: &["#d1242f"],
            fill: None,
            stroke: Some("#d1242f"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-zigzag-round-join",
            title: "Zigzag Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M128 256 L256 144 L384 256 L256 368" fill="none" stroke="#bf3989" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#bf3989"],
            fill: None,
            stroke: Some("#bf3989"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-u-round-join",
            title: "U-Shaped Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 160 L144 352 L368 352 L368 160" fill="none" stroke="#1f883d" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#1f883d"],
            fill: None,
            stroke: Some("#1f883d"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-c-round-join",
            title: "C-Shaped Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M368 160 L144 160 L144 352 L368 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-mirrored-c-round-join",
            title: "Mirrored C-Shaped Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 160 L368 160 L368 352 L144 352" fill="none" stroke="#8250df" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#8250df"],
            fill: None,
            stroke: Some("#8250df"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-inverted-u-round-join",
            title: "Inverted U-Shaped Round-Join Stroke Polyline",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M144 352 L144 160 L368 160 L368 352" fill="none" stroke="#d1242f" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#d1242f"],
            fill: None,
            stroke: Some("#d1242f"),
            connected_components: 1,
            holes: 0,
        },
        &PrimitiveFixtureSpec {
            fixture_id: "stroke-polyline-freeform-round-join-fallback",
            title: "Freeform Round-Join Stroke Fallback",
            primitive_kind: "centerline_stroke",
            family: "stroke",
            svg_body: r##"  <path id="shape_000" d="M104 320 L176 176 L256 272 L328 144 L408 304" fill="none" stroke="#bf3989" stroke-width="36" stroke-linecap="round" stroke-linejoin="round"/>"##,
            palette: &["#bf3989"],
            fill: None,
            stroke: Some("#bf3989"),
            connected_components: 1,
            holes: 0,
        },
    ]
}

fn raster_island_material_body() -> String {
    let mut body = String::from(r##"  <g id="shape_000">"##);
    for row in 0..26_u32 {
        for column in 0..36_u32 {
            let red = 24 + ((column * 53 + row * 97) % 208);
            let green = 24 + ((column * 149 + row * 37 + 73) % 208);
            let blue = 24 + ((column * 83 + row * 191 + 29) % 208);
            body.push_str(&format!(
                r##"
    <rect x="{}" y="{}" width="8" height="8" fill="#{red:02x}{green:02x}{blue:02x}"/>"##,
                112 + column * 8,
                152 + row * 8
            ));
        }
    }
    body.push_str(
        r##"
  </g>"##,
    );
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expected_metrics_round_trip() {
        let metrics = ExpectedMetrics {
            schema_version: default_schema_version(),
            fixture_id: "circle-basic".to_owned(),
            gates: vec![MetricGate {
                metric: "pixel_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(0.0),
                family: "visual".to_owned(),
                blocking: true,
            }],
            expected_primitives: vec!["circle".to_owned()],
            metadata: Metadata::new(),
        };

        let encoded = serde_json::to_string(&metrics).unwrap();
        let decoded: ExpectedMetrics = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.fixture_id, "circle-basic");
        assert_eq!(decoded.gates[0].direction, MetricDirection::Max);
    }

    #[test]
    fn expected_metrics_reject_invalid_gate_values() {
        let metrics = ExpectedMetrics {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            gates: vec![MetricGate {
                metric: "pixel_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(-1.0),
                family: "render".to_owned(),
                blocking: true,
            }],
            expected_primitives: vec![],
            metadata: Metadata::new(),
        };

        let err = metrics.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidExpectedMetricGateValue { metric } if metric == "pixel_error"
        ));

        let metrics = ExpectedMetrics {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            gates: vec![MetricGate {
                metric: "edge_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(f64::INFINITY),
                family: "render".to_owned(),
                blocking: true,
            }],
            expected_primitives: vec![],
            metadata: Metadata::new(),
        };

        let err = metrics.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidExpectedMetricGateValue { metric } if metric == "edge_error"
        ));
    }

    #[test]
    fn fixture_manifest_rejects_invalid_artifact_extensions() {
        let mut manifest = primitive_manifest();
        manifest.source_svg = "source.png".to_owned();

        let err = manifest.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidFixtureFileExtension {
                field: "source_svg",
                extension: ".svg",
                ..
            }
        ));
    }

    #[test]
    fn fixture_manifest_rejects_invalid_artifact_ref_extensions() {
        let mut manifest = primitive_manifest();
        manifest.artifacts.push(ArtifactRef {
            kind: ArtifactKind::SceneGraph,
            path: "scene_graph.svg".to_owned(),
            width: None,
            height: None,
            sha256: None,
        });

        let err = manifest.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidArtifactRefExtension {
                kind: "scene_graph",
                extension: ".json",
                ..
            }
        ));
    }

    #[test]
    fn fixture_manifest_rejects_invalid_raster_inputs() {
        let mut manifest = primitive_manifest();
        manifest.inputs[0].width = 0;

        let err = manifest.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidFixtureRasterDimensions { path } if path == "input-512.png"
        ));

        let mut manifest = primitive_manifest();
        manifest.inputs.push(RasterInput {
            path: "duplicate-512.png".to_owned(),
            width: 512,
            height: 512,
            background: None,
        });

        let err = manifest.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateFixtureRasterSize {
                width: 512,
                height: 512
            }
        ));
    }

    #[test]
    fn ground_truth_rejects_duplicate_shape_ids() {
        let truth = GroundTruth {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            viewport: Viewport::default(),
            palette: vec![],
            shapes: vec![
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: String::new(),
                    params: Metadata::new(),
                    fill: None,
                    stroke: None,
                    visible_mask: None,
                    amodal_mask: None,
                },
                ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: String::new(),
                    params: Metadata::new(),
                    fill: None,
                    stroke: None,
                    visible_mask: None,
                    amodal_mask: None,
                },
            ],
            groups: vec![],
            topology: TopologyTruth::default(),
            metadata: Metadata::new(),
        };

        let err = truth.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateGroundTruthShapeId { shape_id } if shape_id == "shape_000"
        ));
    }

    #[test]
    fn ground_truth_rejects_duplicate_groups_and_unknown_children() {
        let shape = ShapeTruth {
            shape_id: "shape_000".to_owned(),
            kind: "circle".to_owned(),
            expected_strategy: String::new(),
            params: Metadata::new(),
            fill: None,
            stroke: None,
            visible_mask: None,
            amodal_mask: None,
        };
        let truth = GroundTruth {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            viewport: Viewport::default(),
            palette: vec![],
            shapes: vec![shape.clone()],
            groups: vec![
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "same_color_repetition".to_owned(),
                    metadata: Metadata::new(),
                },
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "same_color_repetition".to_owned(),
                    metadata: Metadata::new(),
                },
            ],
            topology: TopologyTruth::default(),
            metadata: Metadata::new(),
        };

        let err = truth.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateGroundTruthGroupId { group_id } if group_id == "group_000"
        ));

        let truth = GroundTruth {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            viewport: Viewport::default(),
            palette: vec![],
            shapes: vec![shape],
            groups: vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: vec!["missing_shape".to_owned()],
                kind: "same_color_repetition".to_owned(),
                metadata: Metadata::new(),
            }],
            topology: TopologyTruth::default(),
            metadata: Metadata::new(),
        };

        let err = truth.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::UnknownGroundTruthGroupChild { group_id, shape_id }
                if group_id == "group_000" && shape_id == "missing_shape"
        ));
    }

    #[test]
    fn generates_minimal_golden_set() {
        let dir =
            std::env::temp_dir().join(format!("morphea-fixtures-test-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }

        let summary = generate_minimal_golden_set(&dir, false).unwrap();
        assert_eq!(summary.fixture_count, 221);

        let fixture_dir = dir.join("primitive-circle-solid");
        assert!(fixture_dir.join("manifest.json").exists());
        assert!(fixture_dir.join("input-512.png").exists());

        let loaded = FixtureBundle::load(fixture_dir).unwrap();
        assert_eq!(loaded.manifest.fixture_id, "primitive-circle-solid");

        assert!(
            dir.join("degradation-compression-circle/input-compressed-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-compression-ellipse/input-compressed-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-compression-rectangle/input-compressed-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-compression-polygon/input-compressed-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-blur-circle/input-blur-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-blur-ellipse/input-blur-128.png")
                .exists()
        );
        assert!(dir.join("degradation-lowres-ellipse/input-64.png").exists());
        assert!(
            dir.join("degradation-lowres-rectangle/input-64.png")
                .exists()
        );
        assert!(
            dir.join("degradation-blur-rectangle/input-blur-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-blur-polygon/input-blur-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-palette-polygon/input-palette-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-noise-ellipse/input-noise-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-noise-rectangle/input-noise-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-noise-polygon/input-noise-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-palette-circle/input-palette-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-palette-ellipse/input-palette-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-palette-rectangle/input-palette-128.png")
                .exists()
        );
        assert!(
            dir.join("degradation-noise-circle/input-noise-128.png")
                .exists()
        );
        assert!(dir.join("degradation-lowres-polygon/input-64.png").exists());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn discovers_fixture_directories_in_stable_order() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-discover-fixtures-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        generate_minimal_golden_set(&dir, false).unwrap();

        let discovered = discover_fixture_directories(&dir).unwrap();
        let fixture_ids = discovered
            .iter()
            .map(|fixture| fixture.fixture_id.as_str())
            .collect::<Vec<_>>();
        let mut expected_ids = minimal_fixture_specs()
            .into_iter()
            .map(|spec| spec.fixture_id)
            .collect::<Vec<_>>();
        expected_ids.sort_unstable();
        assert_eq!(fixture_ids, expected_ids);
        assert_eq!(fixture_ids.first(), Some(&"background-ignore-dark-ellipse"));
        assert_eq!(
            fixture_ids.last(),
            Some(&"stroke-polyline-zigzag-round-join")
        );

        let blur_bundle = FixtureBundle::load(dir.join("degradation-blur-circle")).unwrap();
        assert!(
            blur_bundle
                .manifest
                .inputs
                .iter()
                .any(|input| input.path == "input-blur-128.png"
                    && input.width == 128
                    && input.height == 128)
        );

        let compression_bundle =
            FixtureBundle::load(dir.join("degradation-compression-circle")).unwrap();
        assert!(
            compression_bundle
                .manifest
                .inputs
                .iter()
                .any(|input| input.path == "input-compressed-128.png"
                    && input.width == 128
                    && input.height == 128)
        );

        let palette_bundle = FixtureBundle::load(dir.join("degradation-palette-circle")).unwrap();
        assert!(
            palette_bundle
                .manifest
                .inputs
                .iter()
                .any(|input| input.path == "input-palette-128.png"
                    && input.width == 128
                    && input.height == 128)
        );

        let noise_bundle = FixtureBundle::load(dir.join("degradation-noise-circle")).unwrap();
        assert!(
            noise_bundle
                .manifest
                .inputs
                .iter()
                .any(|input| input.path == "input-noise-128.png"
                    && input.width == 128
                    && input.height == 128)
        );

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn discover_fixture_directories_rejects_duplicate_fixture_ids() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-discover-duplicate-fixtures-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();

        write_manifest_only_fixture(&dir.join("fixture-a"), "duplicate-fixture");
        write_manifest_only_fixture(&dir.join("fixture-b"), "duplicate-fixture");

        let err = discover_fixture_directories(&dir).unwrap_err();
        assert!(matches!(
            err,
            FixtureError::DuplicateFixtureId { fixture_id, .. }
                if fixture_id == "duplicate-fixture"
        ));

        fs::remove_dir_all(dir).unwrap();
    }

    fn primitive_manifest() -> FixtureManifest {
        FixtureManifest {
            schema_version: default_schema_version(),
            fixture_id: "fixture".to_owned(),
            title: "Fixture".to_owned(),
            family: "primitive".to_owned(),
            source_svg: "source.svg".to_owned(),
            inputs: vec![
                RasterInput {
                    path: "input-512.png".to_owned(),
                    width: 512,
                    height: 512,
                    background: None,
                },
                RasterInput {
                    path: "input-256.png".to_owned(),
                    width: 256,
                    height: 256,
                    background: None,
                },
            ],
            ground_truth: "ground_truth.json".to_owned(),
            expected_metrics: "expected_metrics.json".to_owned(),
            artifacts: vec![],
            metadata: Metadata::new(),
        }
    }

    fn write_manifest_only_fixture(path: &Path, fixture_id: &str) {
        fs::create_dir_all(path).unwrap();
        let mut manifest = primitive_manifest();
        manifest.fixture_id = fixture_id.to_owned();
        let encoded = serde_json::to_string_pretty(&manifest).unwrap();
        fs::write(path.join("manifest.json"), encoded).unwrap();
    }
}
