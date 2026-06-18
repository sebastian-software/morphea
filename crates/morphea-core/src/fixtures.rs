use crate::schema::{
    ArtifactKind, ArtifactRef, Metadata, SchemaError, default_schema_version,
    validate_schema_version,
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

fn validate_artifact_ref_extension(artifact: &ArtifactRef) -> Result<(), SchemaError> {
    let (kind, extension) = artifact_kind_extension(&artifact.kind);
    if artifact.path.ends_with(extension) {
        Ok(())
    } else {
        Err(SchemaError::InvalidArtifactRefExtension {
            kind,
            path: artifact.path.clone(),
            extension,
        })
    }
}

fn artifact_kind_extension(kind: &ArtifactKind) -> (&'static str, &'static str) {
    match kind {
        ArtifactKind::SourceSvg => ("source_svg", ".svg"),
        ArtifactKind::InputRaster => ("input_raster", ".png"),
        ArtifactKind::PreviewRaster => ("preview_raster", ".png"),
        ArtifactKind::GroundTruth => ("ground_truth", ".json"),
        ArtifactKind::ExpectedMetrics => ("expected_metrics", ".json"),
        ArtifactKind::EvaluationReport => ("evaluation_report", ".json"),
        ArtifactKind::RenderedRaster => ("rendered_raster", ".png"),
        ArtifactKind::VectorizedSvg => ("vectorized_svg", ".svg"),
        ArtifactKind::LayerMaskBundle => ("layer_mask_bundle", ".json"),
        ArtifactKind::SceneGraph => ("scene_graph", ".json"),
        ArtifactKind::RegionGraph => ("region_graph", ".json"),
        ArtifactKind::AiProposalBundle => ("ai_proposal_bundle", ".json"),
        ArtifactKind::Heatmap => ("heatmap", ".png"),
        ArtifactKind::EdgeDiff => ("edge_diff", ".png"),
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
    render_svg_to_png(&svg, fixture_dir.join("input-512.png"), 512, 512)?;
    render_svg_to_png(&svg, fixture_dir.join("input-256.png"), 256, 256)?;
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
    let rgba = render_svg_to_rgba(svg, width, height)?;
    image::save_buffer_with_format(
        path,
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))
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

impl PrimitiveFixtureSpec {
    fn source_svg(&self) -> String {
        self.svg_for_body(self.svg_body)
    }

    fn svg_for_body(&self, body: &str) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <rect width="512" height="512" fill="#ffffff" fill-opacity="0"/>
{}
</svg>
"##,
            body
        )
    }

    fn visible_mask_svgs(&self) -> Vec<String> {
        if self.primitive_kind == "multi_shape_mark" {
            self.svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| self.svg_for_body(line))
                .collect()
        } else {
            vec![self.source_svg()]
        }
    }

    fn manifest(&self) -> FixtureManifest {
        let mut artifacts = manifest_artifacts();
        artifacts.extend([
            ArtifactRef {
                kind: ArtifactKind::InputRaster,
                path: "input-512.png".to_owned(),
                width: Some(512),
                height: Some(512),
                sha256: None,
            },
            ArtifactRef {
                kind: ArtifactKind::InputRaster,
                path: "input-256.png".to_owned(),
                width: Some(256),
                height: Some(256),
                sha256: None,
            },
            ArtifactRef {
                kind: ArtifactKind::PreviewRaster,
                path: "preview.png".to_owned(),
                width: Some(256),
                height: Some(256),
                sha256: None,
            },
        ]);

        FixtureManifest {
            schema_version: default_schema_version(),
            fixture_id: self.fixture_id.to_owned(),
            title: self.title.to_owned(),
            family: self.family.to_owned(),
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
            artifacts,
            metadata: Metadata::new(),
        }
    }

    fn ground_truth(&self) -> GroundTruth {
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
            metadata: Metadata::new(),
        }
    }

    fn expected_metrics(&self) -> ExpectedMetrics {
        ExpectedMetrics {
            schema_version: default_schema_version(),
            fixture_id: self.fixture_id.to_owned(),
            gates: vec![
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
                MetricGate {
                    metric: "pixel_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(0.001),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "edge_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(0.04),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "local_max_error".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(0.26),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "path_count".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(self.unique_palette_count() as f64),
                    family: "baseline_vectorize".to_owned(),
                    blocking: true,
                },
                MetricGate {
                    metric: "node_count".to_owned(),
                    direction: MetricDirection::Max,
                    value: Some(1400.0),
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
            ],
            expected_primitives: self.expected_primitives(),
            metadata: Metadata::new(),
        }
    }

    fn shape_truths(&self) -> Vec<ShapeTruth> {
        if self.primitive_kind == "multi_shape_mark" {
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
                        kind: "rectangle".to_owned(),
                        expected_strategy: "primitive-rectangle".to_owned(),
                        params: Metadata::new(),
                        fill: Some(color.to_owned()),
                        stroke: None,
                        visible_mask: Some(format!("masks/visible_shape_{index:03}.png")),
                        amodal_mask: None,
                    }
                })
                .collect();
        }

        let params = if self.fixture_id == "layer-cutout-circle-in-square" {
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

    fn expected_primitives(&self) -> Vec<String> {
        if self.primitive_kind == "multi_shape_mark" {
            vec!["rectangle".to_owned(); self.shape_count()]
        } else {
            vec![self.primitive_kind.to_owned()]
        }
    }

    fn group_truths(&self) -> Vec<GroupTruth> {
        if self.primitive_kind == "multi_shape_mark"
            && self.shape_count() > 1
            && self.unique_palette_count() == 1
        {
            return vec![GroupTruth {
                group_id: "group_000".to_owned(),
                children: (0..self.shape_count())
                    .map(|index| format!("shape_{index:03}"))
                    .collect(),
                kind: "same_color_repetition".to_owned(),
            }];
        }
        vec![]
    }

    fn shape_count(&self) -> usize {
        if self.primitive_kind == "multi_shape_mark" {
            self.svg_body
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
        } else {
            1
        }
    }

    fn unique_palette_count(&self) -> usize {
        let mut colors = self.palette.to_vec();
        colors.sort_unstable();
        colors.dedup();
        colors.len()
    }
}

fn minimal_fixture_specs() -> Vec<&'static PrimitiveFixtureSpec> {
    vec![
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
    ]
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
                },
                GroupTruth {
                    group_id: "group_000".to_owned(),
                    children: vec!["shape_000".to_owned()],
                    kind: "same_color_repetition".to_owned(),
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
        assert_eq!(summary.fixture_count, 15);

        let fixture_dir = dir.join("primitive-circle-solid");
        assert!(fixture_dir.join("manifest.json").exists());
        assert!(fixture_dir.join("input-512.png").exists());

        let loaded = FixtureBundle::load(fixture_dir).unwrap();
        assert_eq!(loaded.manifest.fixture_id, "primitive-circle-solid");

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
        assert_eq!(discovered.len(), 15);
        assert_eq!(discovered[0].fixture_id, "layer-cutout-circle-in-square");
        assert_eq!(discovered[14].fixture_id, "stroke-polyline-round-join");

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
