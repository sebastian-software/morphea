use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    PreviewRaster,
    GroundTruth,
    ExpectedMetrics,
    EvaluationReport,
    RenderedRaster,
    VectorizedSvg,
    LayerMaskBundle,
    SceneGraph,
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
        Ok(())
    }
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
}
