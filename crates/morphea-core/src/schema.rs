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
    #[error("AI proposal `{proposal_id}` confidence must be a finite ratio in [0, 1]")]
    InvalidAiProposalConfidence { proposal_id: String },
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
        for proposal in &self.proposals {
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
}
