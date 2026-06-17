use crate::{
    fixtures::{ExpectedMetrics, FixtureBundle, FixtureError, GroundTruth},
    schema::{ArtifactRef, ExportProfile, Metadata, ProducerInfo, Warning, default_schema_version},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvaluationReport {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub input_id: String,
    pub engine_version: String,
    pub profile: ExportProfile,
    pub producer: ProducerInfo,
    pub source_metadata: SourceMetadata,
    pub render_metrics: RenderMetrics,
    pub topology_metrics: TopologyMetrics,
    pub primitive_metrics: PrimitiveMetrics,
    pub editability_metrics: EditabilityMetrics,
    pub ai_proposal_metrics: AiProposalMetrics,
    pub timing: TimingMetrics,
    #[serde(default)]
    pub warnings: Vec<Warning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_mask_bundle: Option<ArtifactRef>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceMetadata {
    pub fixture_id: String,
    pub family: String,
    pub input_width: u32,
    pub input_height: u32,
    #[serde(default)]
    pub ground_truth_shapes: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RenderMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_error: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_error: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_max_error: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TopologyMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_components_expected: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes_expected: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PrimitiveMetrics {
    #[serde(default)]
    pub expected_primitives: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primitive_recovery: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EditabilityMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AiProposalMetrics {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub accepted: u32,
    #[serde(default)]
    pub rejected: u32,
    #[serde(default)]
    pub harmful: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimingMetrics {
    pub elapsed_ms: u128,
    pub render_calls: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<bool>,
}

impl Default for TimingMetrics {
    fn default() -> Self {
        Self {
            elapsed_ms: 0,
            render_calls: 0,
            budget_exhausted: None,
        }
    }
}

impl EvaluationReport {
    pub fn empty_for_fixture(bundle: &FixtureBundle, elapsed: Duration) -> Self {
        let first_input = bundle.manifest.inputs.first();
        Self {
            schema_version: default_schema_version(),
            input_id: bundle.manifest.fixture_id.clone(),
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
            profile: ExportProfile::Debug,
            producer: ProducerInfo::morphea_core(),
            source_metadata: SourceMetadata {
                fixture_id: bundle.manifest.fixture_id.clone(),
                family: bundle.manifest.family.clone(),
                input_width: first_input.map_or(0, |input| input.width),
                input_height: first_input.map_or(0, |input| input.height),
                ground_truth_shapes: bundle.ground_truth.shapes.len(),
            },
            render_metrics: RenderMetrics::default(),
            topology_metrics: TopologyMetrics::from_ground_truth(&bundle.ground_truth),
            primitive_metrics: PrimitiveMetrics::from_expected_metrics(&bundle.expected_metrics),
            editability_metrics: EditabilityMetrics::default(),
            ai_proposal_metrics: AiProposalMetrics::default(),
            timing: TimingMetrics {
                elapsed_ms: elapsed.as_millis(),
                render_calls: 0,
                budget_exhausted: None,
            },
            warnings: vec![Warning {
                code: "vectorization_not_implemented".to_owned(),
                message: "M0 evaluator validated fixture metadata and emitted a schema-valid report without vectorization.".to_owned(),
            }],
            layer_mask_bundle: None,
            artifacts: vec![],
            metadata: Metadata::new(),
        }
    }

    pub fn validate_fixture(path: impl AsRef<std::path::Path>) -> Result<Self, FixtureError> {
        let started = std::time::Instant::now();
        let bundle = FixtureBundle::load(path)?;
        Ok(Self::empty_for_fixture(&bundle, started.elapsed()))
    }
}

impl TopologyMetrics {
    pub fn from_ground_truth(ground_truth: &GroundTruth) -> Self {
        Self {
            connected_components_expected: Some(ground_truth.topology.connected_components),
            holes_expected: Some(ground_truth.topology.holes),
        }
    }
}

impl PrimitiveMetrics {
    pub fn from_expected_metrics(expected_metrics: &ExpectedMetrics) -> Self {
        Self {
            expected_primitives: expected_metrics.expected_primitives.clone(),
            primitive_recovery: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{
        ExpectedMetrics, FixtureManifest, GroundTruth, RasterInput, TopologyTruth, Viewport,
    };

    #[test]
    fn empty_report_is_schema_valid_json() {
        let bundle = FixtureBundle {
            manifest: FixtureManifest {
                schema_version: default_schema_version(),
                fixture_id: "circle-basic".to_owned(),
                title: "Circle Basic".to_owned(),
                family: "primitive".to_owned(),
                source_svg: "source.svg".to_owned(),
                inputs: vec![RasterInput {
                    path: "input-512.png".to_owned(),
                    width: 512,
                    height: 512,
                    background: None,
                }],
                ground_truth: "ground_truth.json".to_owned(),
                expected_metrics: "expected_metrics.json".to_owned(),
                artifacts: vec![],
                metadata: Metadata::new(),
            },
            ground_truth: GroundTruth {
                schema_version: default_schema_version(),
                fixture_id: "circle-basic".to_owned(),
                viewport: Viewport {
                    width: 512,
                    height: 512,
                },
                palette: vec!["#1f6feb".to_owned()],
                shapes: vec![],
                groups: vec![],
                topology: TopologyTruth {
                    connected_components: 1,
                    holes: 0,
                },
                metadata: Metadata::new(),
            },
            expected_metrics: ExpectedMetrics {
                schema_version: default_schema_version(),
                fixture_id: "circle-basic".to_owned(),
                gates: vec![],
                expected_primitives: vec!["circle".to_owned()],
                metadata: Metadata::new(),
            },
        };

        let report = EvaluationReport::empty_for_fixture(&bundle, Duration::from_millis(3));
        let value = serde_json::to_value(report).unwrap();
        assert_eq!(value["schema_version"], crate::schema::SCHEMA_VERSION);
        assert_eq!(
            value["primitive_metrics"]["expected_primitives"][0],
            "circle"
        );
    }
}
