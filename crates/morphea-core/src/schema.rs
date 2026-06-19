use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const SCHEMA_VERSION: &str = "1.0.0";
pub const SCHEMA_MAJOR: u64 = 1;

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("missing schema_version")]
    MissingSchemaVersion,
    #[error("unsupported schema_version `{0}`")]
    UnsupportedSchemaVersion(String),
    #[error("invalid schema_version `{0}`")]
    InvalidSchemaVersion(String),
    #[error("scene graph node `{node_id}` metadata `{field}` must be {expected}")]
    InvalidSceneNodeMetric {
        node_id: String,
        field: &'static str,
        expected: &'static str,
    },
    #[error("duplicate scene graph node id `{node_id}`")]
    DuplicateSceneNodeId { node_id: String },
    #[error("duplicate scene graph group id `{group_id}`")]
    DuplicateSceneGroupId { group_id: String },
    #[error("scene graph group `{group_id}` references unknown node `{node_id}`")]
    UnknownSceneGroupChild { group_id: String, node_id: String },
    #[error("scene graph node `{node_id}` references unknown parent group `{group_id}`")]
    UnknownSceneNodeParentGroup { node_id: String, group_id: String },
    #[error("duplicate region graph region id `{region_id}`")]
    DuplicateRegionGraphRegionId { region_id: String },
    #[error("region graph relationship references unknown region `{region_id}`")]
    UnknownRegionGraphRelationshipRegion { region_id: String },
    #[error("AI proposal `{proposal_id}` confidence must be a finite ratio in [0, 1]")]
    InvalidAiProposalConfidence { proposal_id: String },
    #[error("duplicate AI proposal id `{proposal_id}`")]
    DuplicateAiProposalId { proposal_id: String },
    #[error("duplicate qualitative review sample id `{sample_id}`")]
    DuplicateQualitativeReviewSampleId { sample_id: String },
    #[error(
        "qualitative review sample `{sample_id}` field `{field}` is required for approved samples"
    )]
    InvalidQualitativeReviewSampleField {
        sample_id: String,
        field: &'static str,
    },
    #[error("expected metric gate `{metric}` value must be finite and non-negative")]
    InvalidExpectedMetricGateValue { metric: String },
    #[error("duplicate ground truth shape id `{shape_id}`")]
    DuplicateGroundTruthShapeId { shape_id: String },
    #[error("duplicate ground truth group id `{group_id}`")]
    DuplicateGroundTruthGroupId { group_id: String },
    #[error("ground truth group `{group_id}` references unknown shape `{shape_id}`")]
    UnknownGroundTruthGroupChild { group_id: String, shape_id: String },
    #[error("fixture field `{field}` path `{path}` must end with `{extension}`")]
    InvalidFixtureFileExtension {
        field: &'static str,
        path: String,
        extension: &'static str,
    },
    #[error("artifact kind `{kind}` path `{path}` must end with `{extension}`")]
    InvalidArtifactRefExtension {
        kind: &'static str,
        path: String,
        extension: &'static str,
    },
    #[error("fixture raster input `{path}` dimensions must be positive")]
    InvalidFixtureRasterDimensions { path: String },
    #[error("duplicate fixture raster size {width}x{height}")]
    DuplicateFixtureRasterSize { width: u32, height: u32 },
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Metadata = BTreeMap<String, serde_json::Value>;

pub fn validate_schema_version(version: &str) -> Result<(), SchemaError> {
    let major = version
        .split('.')
        .next()
        .ok_or_else(|| SchemaError::InvalidSchemaVersion(version.to_owned()))?
        .parse::<u64>()
        .map_err(|_| SchemaError::InvalidSchemaVersion(version.to_owned()))?;

    if major == SCHEMA_MAJOR {
        Ok(())
    } else {
        Err(SchemaError::UnsupportedSchemaVersion(version.to_owned()))
    }
}

pub fn default_schema_version() -> String {
    SCHEMA_VERSION.to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportProfile {
    Faithful,
    Editable,
    Compact,
    Compatible,
    Debug,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    SourceSvg,
    InputRaster,
    MaskRaster,
    DenseFeatureMap,
    PreviewRaster,
    GroundTruth,
    ExpectedMetrics,
    EvaluationReport,
    RenderedRaster,
    VectorizedSvg,
    LayerMaskBundle,
    SceneGraph,
    RegionGraph,
    AiProposalBundle,
    Heatmap,
    EdgeDiff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub kind: ArtifactKind,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

pub fn validate_artifact_ref_extension(artifact: &ArtifactRef) -> Result<(), SchemaError> {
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

pub fn artifact_kind_extension(kind: &ArtifactKind) -> (&'static str, &'static str) {
    match kind {
        ArtifactKind::SourceSvg => ("source_svg", ".svg"),
        ArtifactKind::InputRaster => ("input_raster", ".png"),
        ArtifactKind::MaskRaster => ("mask_raster", ".png"),
        ArtifactKind::DenseFeatureMap => ("dense_feature_map", ".json"),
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProducerInfo {
    pub name: String,
    pub version: String,
}

impl ProducerInfo {
    pub fn morphea_core() -> Self {
        Self {
            name: "morphea-core".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Warning {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualitativeReviewSet {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub set_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub samples: Vec<QualitativeReviewSample>,
    #[serde(default)]
    pub metadata: Metadata,
}

impl QualitativeReviewSet {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        let mut sample_ids = BTreeSet::new();
        for sample in &self.samples {
            if !sample_ids.insert(sample.sample_id.clone()) {
                return Err(SchemaError::DuplicateQualitativeReviewSampleId {
                    sample_id: sample.sample_id.clone(),
                });
            }
            sample.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualitativeReviewSample {
    pub sample_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default = "default_qualitative_review_status")]
    pub status: QualitativeReviewStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_note: Option<String>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    #[serde(default)]
    pub metadata: Metadata,
}

impl QualitativeReviewSample {
    pub fn validate(&self) -> Result<(), SchemaError> {
        for artifact in &self.artifacts {
            validate_artifact_ref_extension(artifact)?;
        }
        if self.status == QualitativeReviewStatus::Approved {
            require_qualitative_sample_text(self, &self.source_uri, "source_uri")?;
            require_qualitative_sample_text(self, &self.license_label, "license_label")?;
            require_qualitative_sample_text(self, &self.permission_note, "permission_note")?;
            if self.artifacts.is_empty() {
                return Err(SchemaError::InvalidQualitativeReviewSampleField {
                    sample_id: self.sample_id.clone(),
                    field: "artifacts",
                });
            }
        }
        Ok(())
    }
}

fn require_qualitative_sample_text(
    sample: &QualitativeReviewSample,
    value: &Option<String>,
    field: &'static str,
) -> Result<(), SchemaError> {
    if value
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        Ok(())
    } else {
        Err(SchemaError::InvalidQualitativeReviewSampleField {
            sample_id: sample.sample_id.clone(),
            field,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualitativeReviewStatus {
    NeedsReview,
    Approved,
    Rejected,
}

fn default_qualitative_review_status() -> QualitativeReviewStatus {
    QualitativeReviewStatus::NeedsReview
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionOperationType {
    SplitSegment,
    MergeSegments,
    DeleteArtifact,
    MarkBackground,
    ReassignPalette,
    ReorderLayer,
    AttachGroup,
    DetachGroup,
    OverridePrimitive,
    AnnotateUncertainty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionTargetKind {
    Segment,
    PaletteEntry,
    Layer,
    Group,
    Primitive,
    Mask,
    Region,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionTarget {
    pub target_id: String,
    pub kind: CorrectionTargetKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorrectionOperation {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub operation_id: String,
    pub operation_type: CorrectionOperationType,
    #[serde(default)]
    pub inputs: Vec<CorrectionTarget>,
    #[serde(default)]
    pub outputs: Vec<CorrectionTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneGraph {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub scene_id: String,
    #[serde(default)]
    pub nodes: Vec<SceneNode>,
    #[serde(default)]
    pub groups: Vec<SceneGroup>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneNode {
    pub node_id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_group: Option<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneGroup {
    pub group_id: String,
    #[serde(default)]
    pub children: Vec<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionGraph {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub input_id: String,
    pub image: RegionGraphImage,
    #[serde(default)]
    pub positive_regions: Vec<Region>,
    #[serde(default)]
    pub negative_regions: Vec<Region>,
    #[serde(default)]
    pub relationships: Vec<RegionRelationship>,
    #[serde(default)]
    pub packaging_decisions: Vec<RegionPackagingDecision>,
    pub summary: RegionGraphSummary,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionGraphImage {
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub region_id: String,
    pub kind: RegionKind,
    pub bbox: BoundingBox,
    pub pixel_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape_hint: Option<String>,
    pub source: RegionSource,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    PositiveRegion,
    Hole,
    Cutout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionSource {
    Deterministic,
    AiProposal,
    HumanReviewed,
    GeneratedGroundTruth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionRelationship {
    pub relationship_type: RegionRelationshipType,
    pub from_region_id: String,
    pub to_region_id: String,
    pub source: RegionSource,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionRelationshipType {
    Contains,
    Cuts,
    Touches,
    Overlaps,
    Occludes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionPackagingDecision {
    pub region_id: String,
    pub selected: RegionPackaging,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub rejected: Vec<RegionPackaging>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionPackaging {
    CompoundPath,
    Mask,
    ClipPath,
    PathGroup,
    Primitive,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RegionGraphSummary {
    pub positive_region_count: u32,
    pub negative_region_count: u32,
    pub hole_count: u32,
    pub cutout_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProposalBundle {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub input_id: String,
    pub provider: AiProposalProvider,
    #[serde(default)]
    pub proposals: Vec<AiProposal>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    #[serde(default)]
    pub metadata: Metadata,
}

impl AiProposalBundle {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        for artifact in &self.artifacts {
            validate_artifact_ref_extension(artifact)?;
        }
        let mut proposal_ids = BTreeSet::new();
        for proposal in &self.proposals {
            if !proposal_ids.insert(proposal.proposal_id.clone()) {
                return Err(SchemaError::DuplicateAiProposalId {
                    proposal_id: proposal.proposal_id.clone(),
                });
            }
            for artifact in &proposal.artifacts {
                validate_artifact_ref_extension(artifact)?;
            }
            let Some(confidence) = proposal.confidence else {
                continue;
            };
            if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
                return Err(SchemaError::InvalidAiProposalConfidence {
                    proposal_id: proposal.proposal_id.clone(),
                });
            }
        }
        Ok(())
    }
}

impl SceneGraph {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        let mut node_ids = BTreeSet::new();
        for node in &self.nodes {
            if !node_ids.insert(node.node_id.clone()) {
                return Err(SchemaError::DuplicateSceneNodeId {
                    node_id: node.node_id.clone(),
                });
            }
            validate_optional_ratio_metric(&node.node_id, "candidate_score", &node.metadata)?;
            validate_optional_ratio_metric(&node.node_id, "candidate_confidence", &node.metadata)?;
            validate_optional_non_negative_metric(
                &node.node_id,
                "editability_cost",
                &node.metadata,
            )?;
        }

        let mut group_ids = BTreeSet::new();
        for group in &self.groups {
            if !group_ids.insert(group.group_id.clone()) {
                return Err(SchemaError::DuplicateSceneGroupId {
                    group_id: group.group_id.clone(),
                });
            }
        }

        for group in &self.groups {
            for child in &group.children {
                if !node_ids.contains(child) {
                    return Err(SchemaError::UnknownSceneGroupChild {
                        group_id: group.group_id.clone(),
                        node_id: child.clone(),
                    });
                }
            }
        }

        for node in &self.nodes {
            let Some(parent_group) = &node.parent_group else {
                continue;
            };
            if !group_ids.contains(parent_group) {
                return Err(SchemaError::UnknownSceneNodeParentGroup {
                    node_id: node.node_id.clone(),
                    group_id: parent_group.clone(),
                });
            }
        }
        Ok(())
    }
}

impl RegionGraph {
    pub fn validate(&self) -> Result<(), SchemaError> {
        validate_schema_version(&self.schema_version)?;
        let mut region_ids = BTreeSet::new();
        for region in self
            .positive_regions
            .iter()
            .chain(self.negative_regions.iter())
        {
            if !region_ids.insert(region.region_id.clone()) {
                return Err(SchemaError::DuplicateRegionGraphRegionId {
                    region_id: region.region_id.clone(),
                });
            }
        }

        for relationship in &self.relationships {
            if !region_ids.contains(&relationship.from_region_id) {
                return Err(SchemaError::UnknownRegionGraphRelationshipRegion {
                    region_id: relationship.from_region_id.clone(),
                });
            }
            if !region_ids.contains(&relationship.to_region_id) {
                return Err(SchemaError::UnknownRegionGraphRelationshipRegion {
                    region_id: relationship.to_region_id.clone(),
                });
            }
        }

        for decision in &self.packaging_decisions {
            if !region_ids.contains(&decision.region_id) {
                return Err(SchemaError::UnknownRegionGraphRelationshipRegion {
                    region_id: decision.region_id.clone(),
                });
            }
        }

        Ok(())
    }
}

fn validate_optional_ratio_metric(
    node_id: &str,
    field: &'static str,
    metadata: &Metadata,
) -> Result<(), SchemaError> {
    let Some(value) = metadata.get(field) else {
        return Ok(());
    };
    let Some(value) = value.as_f64() else {
        return Err(SchemaError::InvalidSceneNodeMetric {
            node_id: node_id.to_owned(),
            field,
            expected: "a finite ratio in [0, 1]",
        });
    };
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(SchemaError::InvalidSceneNodeMetric {
            node_id: node_id.to_owned(),
            field,
            expected: "a finite ratio in [0, 1]",
        });
    }
    Ok(())
}

fn validate_optional_non_negative_metric(
    node_id: &str,
    field: &'static str,
    metadata: &Metadata,
) -> Result<(), SchemaError> {
    let Some(value) = metadata.get(field) else {
        return Ok(());
    };
    let Some(value) = value.as_f64() else {
        return Err(SchemaError::InvalidSceneNodeMetric {
            node_id: node_id.to_owned(),
            field,
            expected: "a finite non-negative number",
        });
    };
    if !value.is_finite() || value < 0.0 {
        return Err(SchemaError::InvalidSceneNodeMetric {
            node_id: node_id.to_owned(),
            field,
            expected: "a finite non-negative number",
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProposalProvider {
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiProposal {
    pub proposal_id: String,
    pub proposal_type: AiProposalType,
    pub source: AiProposalSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub targets: Vec<CorrectionTarget>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProposalType {
    Mask,
    Grouping,
    Primitive,
    Layer,
    Repair,
    Material,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProposalSource {
    Deterministic,
    PythonProvider,
    Model,
    Human,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_same_major_schema_version() {
        validate_schema_version("1.9.0").unwrap();
    }

    #[test]
    fn rejects_unknown_major_schema_version() {
        let err = validate_schema_version("2.0.0").unwrap_err();
        assert!(matches!(err, SchemaError::UnsupportedSchemaVersion(_)));
    }

    #[test]
    fn scene_graph_serializes_with_schema_version() {
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![],
            groups: vec![],
            metadata: Metadata::new(),
        };
        let value = serde_json::to_value(graph).unwrap();
        assert_eq!(value["schema_version"], SCHEMA_VERSION);
    }

    #[test]
    fn scene_graph_validates_optional_candidate_metrics() {
        let mut metadata = Metadata::new();
        metadata.insert("candidate_score".to_owned(), serde_json::json!(0.98));
        metadata.insert("candidate_confidence".to_owned(), serde_json::json!(0.95));
        metadata.insert("editability_cost".to_owned(), serde_json::json!(3.0));
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata,
            }],
            groups: vec![],
            metadata: Metadata::new(),
        };

        graph.validate().unwrap();
    }

    #[test]
    fn scene_graph_rejects_invalid_candidate_metrics() {
        let mut metadata = Metadata::new();
        metadata.insert("candidate_score".to_owned(), serde_json::json!(1.1));
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata,
            }],
            groups: vec![],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidSceneNodeMetric {
                field: "candidate_score",
                ..
            }
        ));

        let mut metadata = Metadata::new();
        metadata.insert("candidate_confidence".to_owned(), serde_json::json!("high"));
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata,
            }],
            groups: vec![],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidSceneNodeMetric {
                field: "candidate_confidence",
                ..
            }
        ));

        let mut metadata = Metadata::new();
        metadata.insert("editability_cost".to_owned(), serde_json::json!(-1.0));
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata,
            }],
            groups: vec![],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidSceneNodeMetric {
                field: "editability_cost",
                ..
            }
        ));
    }

    #[test]
    fn scene_graph_rejects_duplicate_node_ids() {
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![
                SceneNode {
                    node_id: "node_000".to_owned(),
                    kind: "circle".to_owned(),
                    parent_group: None,
                    metadata: Metadata::new(),
                },
                SceneNode {
                    node_id: "node_000".to_owned(),
                    kind: "rectangle".to_owned(),
                    parent_group: None,
                    metadata: Metadata::new(),
                },
            ],
            groups: vec![],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateSceneNodeId { node_id } if node_id == "node_000"
        ));
    }

    #[test]
    fn scene_graph_rejects_duplicate_group_ids() {
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata: Metadata::new(),
            }],
            groups: vec![
                SceneGroup {
                    group_id: "group_000".to_owned(),
                    children: vec!["node_000".to_owned()],
                    metadata: Metadata::new(),
                },
                SceneGroup {
                    group_id: "group_000".to_owned(),
                    children: vec!["node_000".to_owned()],
                    metadata: Metadata::new(),
                },
            ],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateSceneGroupId { group_id } if group_id == "group_000"
        ));
    }

    #[test]
    fn scene_graph_rejects_unknown_group_children_and_parent_groups() {
        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata: Metadata::new(),
            }],
            groups: vec![SceneGroup {
                group_id: "group_000".to_owned(),
                children: vec!["missing_node".to_owned()],
                metadata: Metadata::new(),
            }],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::UnknownSceneGroupChild { group_id, node_id }
                if group_id == "group_000" && node_id == "missing_node"
        ));

        let graph = SceneGraph {
            schema_version: default_schema_version(),
            scene_id: "scene".to_owned(),
            nodes: vec![SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: Some("missing_group".to_owned()),
                metadata: Metadata::new(),
            }],
            groups: vec![],
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::UnknownSceneNodeParentGroup { node_id, group_id }
                if node_id == "node_000" && group_id == "missing_group"
        ));
    }

    #[test]
    fn region_graph_serializes_versioned_regions_and_relationships() {
        let graph = RegionGraph {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            image: RegionGraphImage {
                width: 512,
                height: 512,
                background: None,
            },
            positive_regions: vec![Region {
                region_id: "positive_00_0000".to_owned(),
                kind: RegionKind::PositiveRegion,
                bbox: BoundingBox {
                    x: 112,
                    y: 112,
                    width: 288,
                    height: 288,
                },
                pixel_count: 65_536,
                color: Some("#1d4ed8".to_owned()),
                shape_hint: Some("rectangle".to_owned()),
                source: RegionSource::Deterministic,
                metadata: Metadata::new(),
            }],
            negative_regions: vec![Region {
                region_id: "negative_00_0000".to_owned(),
                kind: RegionKind::Hole,
                bbox: BoundingBox {
                    x: 184,
                    y: 184,
                    width: 144,
                    height: 144,
                },
                pixel_count: 16_384,
                color: None,
                shape_hint: Some("circle".to_owned()),
                source: RegionSource::Deterministic,
                metadata: Metadata::new(),
            }],
            relationships: vec![RegionRelationship {
                relationship_type: RegionRelationshipType::Contains,
                from_region_id: "positive_00_0000".to_owned(),
                to_region_id: "negative_00_0000".to_owned(),
                source: RegionSource::Deterministic,
                metadata: Metadata::new(),
            }],
            packaging_decisions: vec![RegionPackagingDecision {
                region_id: "positive_00_0000".to_owned(),
                selected: RegionPackaging::CompoundPath,
                reasons: vec!["enclosed_hole".to_owned()],
                rejected: vec![],
                metadata: Metadata::new(),
            }],
            summary: RegionGraphSummary {
                positive_region_count: 1,
                negative_region_count: 1,
                hole_count: 1,
                cutout_count: 0,
            },
            metadata: Metadata::new(),
        };

        graph.validate().unwrap();
        let value = serde_json::to_value(graph).unwrap();
        assert_eq!(value["schema_version"], SCHEMA_VERSION);
        assert_eq!(value["negative_regions"][0]["kind"], "hole");
        assert_eq!(value["relationships"][0]["relationship_type"], "contains");
        assert_eq!(value["packaging_decisions"][0]["selected"], "compound_path");
    }

    #[test]
    fn region_graph_rejects_duplicate_regions_and_unknown_relationships() {
        let region = Region {
            region_id: "region_000".to_owned(),
            kind: RegionKind::PositiveRegion,
            bbox: BoundingBox {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            pixel_count: 100,
            color: Some("#000000".to_owned()),
            shape_hint: None,
            source: RegionSource::Deterministic,
            metadata: Metadata::new(),
        };
        let graph = RegionGraph {
            schema_version: default_schema_version(),
            input_id: "input.png".to_owned(),
            image: RegionGraphImage {
                width: 10,
                height: 10,
                background: None,
            },
            positive_regions: vec![region.clone(), region],
            negative_regions: vec![],
            relationships: vec![],
            packaging_decisions: vec![],
            summary: RegionGraphSummary::default(),
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateRegionGraphRegionId { region_id }
                if region_id == "region_000"
        ));

        let graph = RegionGraph {
            schema_version: default_schema_version(),
            input_id: "input.png".to_owned(),
            image: RegionGraphImage {
                width: 10,
                height: 10,
                background: None,
            },
            positive_regions: vec![],
            negative_regions: vec![],
            relationships: vec![RegionRelationship {
                relationship_type: RegionRelationshipType::Contains,
                from_region_id: "missing".to_owned(),
                to_region_id: "also_missing".to_owned(),
                source: RegionSource::Deterministic,
                metadata: Metadata::new(),
            }],
            packaging_decisions: vec![],
            summary: RegionGraphSummary::default(),
            metadata: Metadata::new(),
        };

        let err = graph.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::UnknownRegionGraphRelationshipRegion { region_id }
                if region_id == "missing"
        ));
    }

    #[test]
    fn correction_operation_serializes_structured_targets() {
        let operation = CorrectionOperation {
            schema_version: default_schema_version(),
            operation_id: "op-001".to_owned(),
            operation_type: CorrectionOperationType::MergeSegments,
            inputs: vec![CorrectionTarget {
                target_id: "segment_000".to_owned(),
                kind: CorrectionTargetKind::Segment,
            }],
            outputs: vec![CorrectionTarget {
                target_id: "segment_merged".to_owned(),
                kind: CorrectionTargetKind::Segment,
            }],
            rationale: Some("same visible shape".to_owned()),
            metadata: Metadata::new(),
        };
        let value = serde_json::to_value(operation).unwrap();
        assert_eq!(value["operation_type"], "merge_segments");
        assert_eq!(value["inputs"][0]["kind"], "segment");
    }

    #[test]
    fn ai_proposal_bundle_serializes_versioned_provider_and_proposals() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Grouping,
                source: AiProposalSource::Deterministic,
                confidence: Some(0.75),
                targets: vec![CorrectionTarget {
                    target_id: "group_000".to_owned(),
                    kind: CorrectionTargetKind::Group,
                }],
                artifacts: vec![],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        bundle.validate().unwrap();
        let value = serde_json::to_value(bundle).unwrap();
        assert_eq!(value["schema_version"], SCHEMA_VERSION);
        assert_eq!(value["provider"]["name"], "deterministic-smoke-provider");
        assert_eq!(value["proposals"][0]["proposal_type"], "grouping");
        assert_eq!(value["proposals"][0]["source"], "deterministic");
        assert_eq!(value["proposals"][0]["targets"][0]["kind"], "group");
    }

    #[test]
    fn ai_proposal_bundle_rejects_invalid_confidence() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Grouping,
                source: AiProposalSource::Deterministic,
                confidence: Some(1.1),
                targets: vec![],
                artifacts: vec![],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        let err = bundle.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidAiProposalConfidence { proposal_id }
                if proposal_id == "proposal_000"
        ));
    }

    #[test]
    fn ai_proposal_bundle_rejects_duplicate_proposal_ids() {
        let proposal = AiProposal {
            proposal_id: "proposal_000".to_owned(),
            proposal_type: AiProposalType::Grouping,
            source: AiProposalSource::Deterministic,
            confidence: Some(0.75),
            targets: vec![],
            artifacts: vec![],
            metadata: Metadata::new(),
        };
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![proposal.clone(), proposal],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        let err = bundle.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateAiProposalId { proposal_id }
                if proposal_id == "proposal_000"
        ));
    }

    #[test]
    fn qualitative_review_set_accepts_approved_sample_with_license_metadata() {
        let set = QualitativeReviewSet {
            schema_version: default_schema_version(),
            set_id: "real-world-qualitative-review".to_owned(),
            description: None,
            samples: vec![QualitativeReviewSample {
                sample_id: "sample_000".to_owned(),
                title: Some("Approved logo sample".to_owned()),
                status: QualitativeReviewStatus::Approved,
                source_uri: Some("internal://brand-assets/sample_000".to_owned()),
                license_label: Some("internal permission".to_owned()),
                permission_note: Some("Approved for qualitative regression use".to_owned()),
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::InputRaster,
                    path: "sample_000/input.png".to_owned(),
                    width: Some(512),
                    height: Some(512),
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            metadata: Metadata::new(),
        };

        set.validate().unwrap();
        let value = serde_json::to_value(set).unwrap();
        assert_eq!(value["samples"][0]["status"], "approved");
        assert_eq!(value["samples"][0]["artifacts"][0]["kind"], "input_raster");
    }

    #[test]
    fn qualitative_review_set_requires_license_metadata_for_approved_samples() {
        let set = QualitativeReviewSet {
            schema_version: default_schema_version(),
            set_id: "real-world-qualitative-review".to_owned(),
            description: None,
            samples: vec![QualitativeReviewSample {
                sample_id: "sample_000".to_owned(),
                title: None,
                status: QualitativeReviewStatus::Approved,
                source_uri: Some("internal://brand-assets/sample_000".to_owned()),
                license_label: None,
                permission_note: Some("Approved for qualitative regression use".to_owned()),
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::InputRaster,
                    path: "sample_000/input.png".to_owned(),
                    width: None,
                    height: None,
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            metadata: Metadata::new(),
        };

        let err = set.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidQualitativeReviewSampleField {
                sample_id,
                field: "license_label",
            } if sample_id == "sample_000"
        ));
    }

    #[test]
    fn qualitative_review_set_rejects_duplicate_sample_ids() {
        let sample = QualitativeReviewSample {
            sample_id: "sample_000".to_owned(),
            title: None,
            status: QualitativeReviewStatus::NeedsReview,
            source_uri: None,
            license_label: None,
            permission_note: None,
            artifacts: vec![],
            metadata: Metadata::new(),
        };
        let set = QualitativeReviewSet {
            schema_version: default_schema_version(),
            set_id: "real-world-qualitative-review".to_owned(),
            description: None,
            samples: vec![sample.clone(), sample],
            metadata: Metadata::new(),
        };

        let err = set.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::DuplicateQualitativeReviewSampleId { sample_id }
                if sample_id == "sample_000"
        ));
    }

    #[test]
    fn ai_proposal_bundle_rejects_invalid_bundle_artifact_extension() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![],
            artifacts: vec![ArtifactRef {
                kind: ArtifactKind::AiProposalBundle,
                path: "ai_proposals.txt".to_owned(),
                width: None,
                height: None,
                sha256: None,
            }],
            metadata: Metadata::new(),
        };

        let err = bundle.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidArtifactRefExtension {
                kind: "ai_proposal_bundle",
                path,
                extension: ".json",
            } if path == "ai_proposals.txt"
        ));
    }

    #[test]
    fn ai_proposal_bundle_accepts_mask_raster_proposal_artifacts() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Mask,
                source: AiProposalSource::Deterministic,
                confidence: Some(0.75),
                targets: vec![CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: CorrectionTargetKind::Mask,
                }],
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::MaskRaster,
                    path: "visible_shape_000.png".to_owned(),
                    width: None,
                    height: None,
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        bundle.validate().unwrap();
        let value = serde_json::to_value(bundle).unwrap();
        assert_eq!(value["proposals"][0]["proposal_type"], "mask");
        assert_eq!(value["proposals"][0]["artifacts"][0]["kind"], "mask_raster");
    }

    #[test]
    fn ai_proposal_bundle_accepts_dense_feature_map_proposal_artifacts() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Primitive,
                source: AiProposalSource::Deterministic,
                confidence: Some(0.75),
                targets: vec![CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: CorrectionTargetKind::Mask,
                }],
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::DenseFeatureMap,
                    path: "dense_features.json".to_owned(),
                    width: None,
                    height: None,
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        bundle.validate().unwrap();
        let value = serde_json::to_value(bundle).unwrap();
        assert_eq!(value["proposals"][0]["proposal_type"], "primitive");
        assert_eq!(
            value["proposals"][0]["artifacts"][0]["kind"],
            "dense_feature_map"
        );
    }

    #[test]
    fn ai_proposal_bundle_rejects_invalid_proposal_artifact_extension() {
        let bundle = AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-smoke-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Repair,
                source: AiProposalSource::Deterministic,
                confidence: Some(0.75),
                targets: vec![],
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::VectorizedSvg,
                    path: "candidate.json".to_owned(),
                    width: None,
                    height: None,
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };

        let err = bundle.validate().unwrap_err();
        assert!(matches!(
            err,
            SchemaError::InvalidArtifactRefExtension {
                kind: "vectorized_svg",
                path,
                extension: ".svg",
            } if path == "candidate.json"
        ));
    }
}
