use crate::{
    fixtures::{
        ExpectedMetrics, FixtureBundle, FixtureError, GroundTruth, MetricDirection, MetricGate,
        read_json, render_svg_to_rgba,
    },
    region_graph::{RegionGraphOptions, build_region_graph_from_image},
    schema::{
        AiProposal, AiProposalBundle, ArtifactKind, ArtifactRef, ExportProfile, Metadata,
        ProducerInfo, Warning, default_schema_version,
    },
};
use resvg::usvg;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvaluationReport {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub input_id: String,
    pub engine_version: String,
    pub profile: ExportProfile,
    pub producer: ProducerInfo,
    pub source_metadata: SourceMetadata,
    pub passed: bool,
    pub render_metrics: RenderMetrics,
    pub topology_metrics: TopologyMetrics,
    pub primitive_metrics: PrimitiveMetrics,
    pub editability_metrics: EditabilityMetrics,
    pub ai_proposal_metrics: AiProposalMetrics,
    #[serde(default)]
    pub gate_results: Vec<MetricGateResult>,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricGateResult {
    pub metric: String,
    pub direction: MetricDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<f64>,
    pub blocking: bool,
    pub status: MetricGateStatus,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricGateStatus {
    Passed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvaluationOptions {
    pub artifacts_dir: Option<PathBuf>,
    pub baseline_vectorize: bool,
    pub ai_proposals: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TopologyMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_components_expected: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_components_actual: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes_expected: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes_actual: Option<u32>,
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

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TimingMetrics {
    pub elapsed_ms: u128,
    pub render_calls: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<bool>,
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
            passed: true,
            render_metrics: RenderMetrics::default(),
            topology_metrics: TopologyMetrics::from_ground_truth(&bundle.ground_truth),
            primitive_metrics: PrimitiveMetrics::from_expected_metrics(&bundle.expected_metrics),
            editability_metrics: EditabilityMetrics::default(),
            ai_proposal_metrics: AiProposalMetrics::default(),
            gate_results: vec![],
            timing: TimingMetrics {
                elapsed_ms: elapsed.as_millis(),
                render_calls: 0,
                budget_exhausted: None,
            },
            warnings: vec![not_vectorized_warning()],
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

    pub fn evaluate_fixture(
        path: impl AsRef<std::path::Path>,
        options: EvaluationOptions,
    ) -> Result<Self, FixtureError> {
        let started = std::time::Instant::now();
        let bundle = FixtureBundle::load(path)?;
        let mut report = Self::empty_for_fixture(&bundle, started.elapsed());
        let input = bundle.manifest.inputs.first().ok_or_else(|| {
            FixtureError::MissingArtifact("fixture has no raster inputs".to_owned())
        })?;
        let input_path = bundle.base_path.join(&input.path);
        let background = parse_optional_background(input.background.as_deref())?;
        let active_gates: Vec<MetricGate>;
        if options.baseline_vectorize {
            let comparison =
                compare_baseline_vectorization(&bundle, options.artifacts_dir.as_deref())?;
            report.profile = ExportProfile::Faithful;
            report.render_metrics = comparison.metrics;
            report.topology_metrics = TopologyMetrics::from_ground_truth(&bundle.ground_truth)
                .with_actual(comparison.topology_metrics);
            report.editability_metrics = comparison.editability_metrics;
            report.timing.render_calls = 1;
            report.artifacts = comparison.artifacts;
            active_gates = gates_for_family(&bundle.expected_metrics.gates, "baseline_vectorize");
            report.gate_results = evaluate_metric_gates(&active_gates, &report);
            report.passed = !report
                .gate_results
                .iter()
                .any(|gate| gate.blocking && matches!(gate.status, MetricGateStatus::Failed));
            if active_gates.is_empty() {
                report.warnings = vec![missing_baseline_gate_warning()];
            } else {
                report.warnings = vec![];
            }
        } else {
            let comparison = compare_source_render(&bundle, options.artifacts_dir.as_deref())?;
            report.render_metrics = comparison.metrics;
            report.topology_metrics = TopologyMetrics::from_ground_truth(&bundle.ground_truth)
                .with_actual(comparison.topology_metrics);
            report.timing.render_calls = 1;
            report.artifacts = comparison.artifacts;
            active_gates =
                gates_excluding_family(&bundle.expected_metrics.gates, "baseline_vectorize");
            report.gate_results = evaluate_metric_gates(&active_gates, &report);
            report.passed = !report
                .gate_results
                .iter()
                .any(|gate| gate.blocking && matches!(gate.status, MetricGateStatus::Failed));
        }
        if let Some(ai_proposals) = &options.ai_proposals {
            apply_ai_proposal_bundle(
                &mut report,
                ai_proposals,
                AiProposalScoringContext {
                    input_path: &input_path,
                    background,
                    gates: &active_gates,
                },
            )?;
        }
        attach_region_graph_evidence(
            &mut report,
            &input.path,
            &input_path,
            background,
            options.artifacts_dir.as_deref(),
        )?;
        report.timing.elapsed_ms = started.elapsed().as_millis();
        Ok(report)
    }
}

fn attach_region_graph_evidence(
    report: &mut EvaluationReport,
    input_id: &str,
    input_path: &Path,
    background: Option<[u8; 3]>,
    artifacts_dir: Option<&Path>,
) -> Result<(), FixtureError> {
    let graph = build_region_graph_from_image(
        input_id.to_owned(),
        input_path,
        RegionGraphOptions {
            background,
            ..RegionGraphOptions::default()
        },
    )
    .map_err(|err| FixtureError::Render(err.to_string()))?;

    report.metadata.insert(
        "region_graph_summary".to_owned(),
        serde_json::to_value(&graph.summary)?,
    );
    report.metadata.insert(
        "region_graph_packaging_decisions".to_owned(),
        serde_json::json!(graph.packaging_decisions.len()),
    );

    if let Some(artifacts_dir) = artifacts_dir {
        fs::create_dir_all(artifacts_dir)?;
        let path = artifacts_dir.join("region_graph.json");
        fs::write(&path, serde_json::to_string_pretty(&graph)?)?;
        report.artifacts.push(ArtifactRef {
            kind: ArtifactKind::RegionGraph,
            path: path.display().to_string(),
            width: Some(graph.image.width),
            height: Some(graph.image.height),
            sha256: None,
        });
    }

    Ok(())
}

fn apply_ai_proposal_bundle(
    report: &mut EvaluationReport,
    path: &Path,
    context: AiProposalScoringContext<'_>,
) -> Result<(), FixtureError> {
    let bundle: AiProposalBundle = read_json(path)?;
    bundle.validate()?;
    let deterministic_passed = report.passed;
    let deterministic_render_metrics = report.render_metrics.clone();
    let deterministic_topology_metrics = report.topology_metrics.clone();
    let deterministic_editability_metrics = report.editability_metrics.clone();
    let proposal_bundle_dir = path.parent();
    let mut accepted = 0_u32;
    let mut rejected = 0_u32;
    let mut harmful = 0_u32;
    let mut ai_render_calls = 0_u32;
    let mut deterministic_plus_ai_passed = report.passed;
    let mut deterministic_plus_ai_render_metrics = report.render_metrics.clone();
    let mut deterministic_plus_ai_topology_metrics = report.topology_metrics.clone();
    let mut deterministic_plus_ai_editability_metrics = report.editability_metrics.clone();
    let mut proposal_decisions = Vec::with_capacity(bundle.proposals.len());

    for proposal in &bundle.proposals {
        let outcome = ai_proposal_decision(proposal, report, proposal_bundle_dir, &context)?;
        ai_render_calls += outcome.render_calls;
        if outcome.accepted {
            accepted += 1;
            if let Some(candidate) = &outcome.candidate {
                deterministic_plus_ai_passed = candidate.passed_gates;
                deterministic_plus_ai_render_metrics = candidate.render_metrics.clone();
                deterministic_plus_ai_topology_metrics = candidate.topology_metrics.clone();
                deterministic_plus_ai_editability_metrics = candidate.editability_metrics.clone();
            }
        } else if outcome.harmful {
            harmful += 1;
        } else {
            rejected += 1;
        }
        proposal_decisions.push(outcome.value);
    }
    let proposal_summary = ai_proposal_summary(&bundle.proposals);

    report.timing.render_calls += ai_render_calls;
    report.ai_proposal_metrics = AiProposalMetrics {
        enabled: true,
        accepted,
        rejected,
        harmful,
    };
    report.artifacts.push(ArtifactRef {
        kind: ArtifactKind::AiProposalBundle,
        path: path.display().to_string(),
        width: None,
        height: None,
        sha256: None,
    });
    report.metadata.insert(
        "ai_proposal_provider".to_owned(),
        serde_json::json!({
            "name": bundle.provider.name,
            "version": bundle.provider.version,
            "model": bundle.provider.model,
            "model_revision": bundle.provider.model_revision,
        }),
    );
    report.metadata.insert(
        "ai_proposal_decisions".to_owned(),
        serde_json::json!(proposal_decisions),
    );
    report.metadata.insert(
        "ai_proposal_summary".to_owned(),
        serde_json::json!(proposal_summary),
    );
    report.metadata.insert(
        "ai_ablation".to_owned(),
        serde_json::json!({
            "mode": if accepted > 0 {
                "verified_candidate_svg_proposals"
            } else {
                "report_only_rejected_proposals"
            },
            "scoring_status": {
                "implemented": true,
                "mode": "renderer_verified_candidate_svg_scoring",
                "acceptance_enabled": true,
                "accepted_artifact_kind": "vectorized_svg",
                "criteria": ai_proposal_required_scoring(),
            },
            "deterministic_only": {
                "passed": deterministic_passed,
                "render_metrics": deterministic_render_metrics,
                "topology_metrics": deterministic_topology_metrics,
                "editability_metrics": deterministic_editability_metrics,
            },
            "deterministic_plus_ai": {
                "passed": deterministic_plus_ai_passed,
                "render_metrics": deterministic_plus_ai_render_metrics,
                "topology_metrics": deterministic_plus_ai_topology_metrics,
                "editability_metrics": deterministic_plus_ai_editability_metrics,
                "accepted": accepted,
                "rejected": rejected,
                "harmful": harmful,
            },
            "delta": {
                "accepted_proposals": accepted,
                "rejected_proposals": rejected,
                "harmful_proposals": harmful,
                "pixel_error": render_metric_delta(
                    deterministic_render_metrics.pixel_error,
                    deterministic_plus_ai_render_metrics.pixel_error,
                ),
                "edge_error": render_metric_delta(
                    deterministic_render_metrics.edge_error,
                    deterministic_plus_ai_render_metrics.edge_error,
                ),
                "local_max_error": render_metric_delta(
                    deterministic_render_metrics.local_max_error,
                    deterministic_plus_ai_render_metrics.local_max_error,
                ),
                "connected_components_actual": optional_u32_delta(
                    deterministic_topology_metrics.connected_components_actual,
                    deterministic_plus_ai_topology_metrics.connected_components_actual,
                ),
                "holes_actual": optional_u32_delta(
                    deterministic_topology_metrics.holes_actual,
                    deterministic_plus_ai_topology_metrics.holes_actual,
                ),
                "editability_cost": optional_u32_delta(
                    editability_cost_from_metrics(&deterministic_editability_metrics),
                    editability_cost_from_metrics(&deterministic_plus_ai_editability_metrics),
                ),
            },
        }),
    );
    Ok(())
}

fn ai_proposal_summary(proposals: &[AiProposal]) -> serde_json::Value {
    let mut proposal_types = BTreeMap::<String, usize>::new();
    let mut proposal_sources = BTreeMap::<String, usize>::new();
    let mut target_kinds = BTreeMap::<String, usize>::new();
    let mut artifact_kinds = BTreeMap::<String, usize>::new();

    for proposal in proposals {
        increment_count(
            &mut proposal_types,
            serialized_enum_name(&proposal.proposal_type),
        );
        increment_count(
            &mut proposal_sources,
            serialized_enum_name(&proposal.source),
        );
        for target in &proposal.targets {
            increment_count(&mut target_kinds, serialized_enum_name(&target.kind));
        }
        for artifact in &proposal.artifacts {
            increment_count(&mut artifact_kinds, serialized_enum_name(&artifact.kind));
        }
    }

    serde_json::json!({
        "proposal_count": proposals.len(),
        "proposal_types": count_summary(proposal_types),
        "proposal_sources": count_summary(proposal_sources),
        "target_kinds": count_summary(target_kinds),
        "artifact_kinds": count_summary(artifact_kinds),
    })
}

fn serialized_enum_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned())
}

fn increment_count(counts: &mut BTreeMap<String, usize>, key: String) {
    *counts.entry(key).or_default() += 1;
}

fn count_summary(counts: BTreeMap<String, usize>) -> Vec<serde_json::Value> {
    counts
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect()
}

struct AiProposalScoringContext<'a> {
    input_path: &'a Path,
    background: Option<[u8; 3]>,
    gates: &'a [MetricGate],
}

#[derive(Debug, Clone, PartialEq)]
struct CandidateSvgScore {
    artifact_path: String,
    render_metrics: RenderMetrics,
    topology_metrics: TopologyMetrics,
    editability_metrics: EditabilityMetrics,
    gate_results: Vec<MetricGateResult>,
    passed_gates: bool,
}

struct AiProposalDecisionOutcome {
    value: serde_json::Value,
    accepted: bool,
    harmful: bool,
    render_calls: u32,
    candidate: Option<CandidateSvgScore>,
}

fn ai_proposal_decision(
    proposal: &AiProposal,
    report: &EvaluationReport,
    proposal_bundle_dir: Option<&Path>,
    context: &AiProposalScoringContext<'_>,
) -> Result<AiProposalDecisionOutcome, FixtureError> {
    let candidate = score_candidate_svg_artifact(proposal, report, proposal_bundle_dir, context)?;
    let render_calls = u32::from(candidate.is_some());
    let (decision, decision_reason, accepted, harmful) = match &candidate {
        Some(candidate) if candidate_worsens_render_metrics(&report.render_metrics, candidate) => {
            ("harmful", "candidate_worsens_render_metrics", false, true)
        }
        Some(candidate)
            if candidate_worsens_editability_cost(&report.editability_metrics, candidate) =>
        {
            (
                "rejected",
                "candidate_worsens_editability_cost",
                false,
                false,
            )
        }
        Some(candidate) if !candidate.passed_gates => {
            ("rejected", "candidate_fails_metric_gates", false, false)
        }
        Some(_) => ("accepted", "renderer_verified_candidate", true, false),
        None => (
            "rejected",
            "proposal_has_no_applied_candidate",
            false,
            false,
        ),
    };
    let proposal_effect = if accepted {
        "candidate_svg_verified"
    } else if candidate.is_some() {
        "candidate_svg_rejected"
    } else {
        "not_applied_report_only"
    };

    Ok(AiProposalDecisionOutcome {
        value: serde_json::json!({
            "proposal_id": &proposal.proposal_id,
            "proposal_type": &proposal.proposal_type,
            "source": &proposal.source,
            "confidence": proposal.confidence,
            "target_count": proposal.targets.len(),
            "artifact_count": proposal.artifacts.len(),
            "target_kinds": proposal_target_kind_summary(proposal),
            "artifact_kinds": proposal_artifact_kind_summary(proposal),
            "decision": decision,
            "decision_reason": decision_reason,
            "rejection_reason": (!accepted).then_some(decision_reason),
            "proposal_effect": proposal_effect,
            "harmful": harmful,
            "scoring": ai_proposal_scoring(proposal, report, candidate.as_ref()),
        }),
        accepted,
        harmful,
        render_calls,
        candidate,
    })
}

fn proposal_target_kind_summary(proposal: &AiProposal) -> Vec<serde_json::Value> {
    let mut target_kinds = BTreeMap::<String, usize>::new();
    for target in &proposal.targets {
        increment_count(&mut target_kinds, serialized_enum_name(&target.kind));
    }
    count_summary(target_kinds)
}

fn proposal_artifact_kind_summary(proposal: &AiProposal) -> Vec<serde_json::Value> {
    let mut artifact_kinds = BTreeMap::<String, usize>::new();
    for artifact in &proposal.artifacts {
        increment_count(&mut artifact_kinds, serialized_enum_name(&artifact.kind));
    }
    count_summary(artifact_kinds)
}

fn ai_proposal_scoring(
    proposal: &AiProposal,
    report: &EvaluationReport,
    candidate: Option<&CandidateSvgScore>,
) -> serde_json::Value {
    serde_json::json!({
        "proposal_id": &proposal.proposal_id,
        "mode": if candidate.is_some() {
            "candidate_svg_scoring"
        } else {
            "report_only_rejection"
        },
        "acceptance_enabled": candidate.is_some(),
        "renderer_verified_render_delta": render_delta_score(
            &report.render_metrics,
            candidate.map(|candidate| &candidate.render_metrics),
        ),
        "topology_recovery_delta": topology_delta_score(
            &report.topology_metrics,
            candidate.map(|candidate| &candidate.topology_metrics),
        ),
        "editability_cost_delta": editability_delta_score(
            &report.editability_metrics,
            candidate.map(|candidate| &candidate.editability_metrics),
        ),
        "target_geometry_verification": target_geometry_verification_score(proposal, candidate),
        "candidate_gate_results": candidate.map(|candidate| &candidate.gate_results),
        "candidate_gates_passed": candidate.map(|candidate| candidate.passed_gates),
    })
}

fn score_candidate_svg_artifact(
    proposal: &AiProposal,
    report: &EvaluationReport,
    proposal_bundle_dir: Option<&Path>,
    context: &AiProposalScoringContext<'_>,
) -> Result<Option<CandidateSvgScore>, FixtureError> {
    let Some(artifact) = proposal
        .artifacts
        .iter()
        .find(|artifact| artifact.kind == ArtifactKind::VectorizedSvg)
    else {
        return Ok(None);
    };

    let artifact_path = resolve_proposal_artifact_path(&artifact.path, proposal_bundle_dir);
    let svg = fs::read_to_string(&artifact_path)?;
    let comparison = compare_svg_to_raster(&svg, context.input_path, None, context.background)?;
    let editability_metrics = svg_editability_metrics(&svg)?;
    let mut candidate_report = report.clone();
    candidate_report.render_metrics = comparison.metrics.clone();
    candidate_report.topology_metrics = report
        .topology_metrics
        .clone()
        .with_actual(comparison.topology_metrics.clone());
    candidate_report.editability_metrics = editability_metrics.clone();
    let gate_results = evaluate_metric_gates(context.gates, &candidate_report);
    let passed_gates = !gate_results
        .iter()
        .any(|gate| gate.blocking && matches!(gate.status, MetricGateStatus::Failed));

    Ok(Some(CandidateSvgScore {
        artifact_path: artifact_path.display().to_string(),
        render_metrics: comparison.metrics,
        topology_metrics: candidate_report.topology_metrics,
        editability_metrics,
        gate_results,
        passed_gates,
    }))
}

fn resolve_proposal_artifact_path(
    artifact_path: &str,
    proposal_bundle_dir: Option<&Path>,
) -> PathBuf {
    let path = PathBuf::from(artifact_path);
    if path.is_absolute() {
        path
    } else if let Some(bundle_dir) = proposal_bundle_dir {
        bundle_dir.join(path)
    } else {
        path
    }
}

fn candidate_worsens_render_metrics(
    baseline: &RenderMetrics,
    candidate: &CandidateSvgScore,
) -> bool {
    metric_worse(baseline.pixel_error, candidate.render_metrics.pixel_error)
        || metric_worse(baseline.edge_error, candidate.render_metrics.edge_error)
        || metric_worse(
            baseline.local_max_error,
            candidate.render_metrics.local_max_error,
        )
}

fn metric_worse(baseline: Option<f64>, candidate: Option<f64>) -> bool {
    let Some(baseline) = baseline else {
        return false;
    };
    let Some(candidate) = candidate else {
        return false;
    };
    candidate > baseline + f64::EPSILON
}

fn candidate_worsens_editability_cost(
    baseline: &EditabilityMetrics,
    candidate: &CandidateSvgScore,
) -> bool {
    let Some(baseline_cost) = editability_cost_from_metrics(baseline) else {
        return false;
    };
    let Some(candidate_cost) = editability_cost_from_metrics(&candidate.editability_metrics) else {
        return false;
    };
    candidate_cost > baseline_cost
}

fn render_delta_score(
    baseline: &RenderMetrics,
    candidate: Option<&RenderMetrics>,
) -> serde_json::Value {
    let candidate = candidate.unwrap_or(baseline);
    let measured = candidate.pixel_error.is_some()
        && candidate.edge_error.is_some()
        && candidate.local_max_error.is_some();
    serde_json::json!({
        "status": if measured {
            "measured"
        } else {
            "unavailable_without_render_metrics"
        },
        "renderer_verified": measured,
        "baseline": baseline,
        "candidate": candidate,
        "delta": {
            "pixel_error": render_metric_delta(baseline.pixel_error, candidate.pixel_error),
            "edge_error": render_metric_delta(baseline.edge_error, candidate.edge_error),
            "local_max_error": render_metric_delta(
                baseline.local_max_error,
                candidate.local_max_error,
            ),
        },
    })
}

fn topology_delta_score(
    baseline: &TopologyMetrics,
    candidate: Option<&TopologyMetrics>,
) -> serde_json::Value {
    let candidate = candidate.unwrap_or(baseline);
    let measured =
        candidate.connected_components_actual.is_some() && candidate.holes_actual.is_some();
    serde_json::json!({
        "status": if measured {
            "measured"
        } else {
            "unavailable_without_topology_metrics"
        },
        "baseline": baseline,
        "candidate": candidate,
        "delta": {
            "connected_components_actual": optional_u32_delta(
                baseline.connected_components_actual,
                candidate.connected_components_actual,
            ),
            "holes_actual": optional_u32_delta(baseline.holes_actual, candidate.holes_actual),
        },
    })
}

fn editability_delta_score(
    baseline: &EditabilityMetrics,
    candidate: Option<&EditabilityMetrics>,
) -> serde_json::Value {
    let candidate = candidate.unwrap_or(baseline);
    let baseline_cost = editability_cost_from_metrics(baseline);
    let candidate_cost = editability_cost_from_metrics(candidate);
    serde_json::json!({
        "status": if baseline_cost.is_some() && candidate_cost.is_some() {
            "measured"
        } else {
            "unavailable_without_editability_metrics"
        },
        "model": "node_count + 4 * path_count",
        "baseline_path_count": baseline.path_count,
        "baseline_node_count": baseline.node_count,
        "baseline_cost": baseline_cost,
        "candidate_path_count": candidate.path_count,
        "candidate_node_count": candidate.node_count,
        "candidate_cost": candidate_cost,
        "delta": optional_u32_delta(baseline_cost, candidate_cost),
    })
}

fn target_geometry_verification_score(
    proposal: &AiProposal,
    candidate: Option<&CandidateSvgScore>,
) -> serde_json::Value {
    let status = if candidate.is_some() {
        "verified_candidate_svg_artifact"
    } else if proposal.targets.is_empty() && proposal.artifacts.is_empty() {
        "unavailable_no_targets_or_candidate_geometry"
    } else if proposal.artifacts.is_empty() {
        "failed_missing_candidate_geometry_artifact"
    } else {
        "unverified_candidate_geometry_artifact"
    };
    serde_json::json!({
        "status": status,
        "passed": candidate.is_some(),
        "target_count": proposal.targets.len(),
        "artifact_count": proposal.artifacts.len(),
        "verified_target_count": if candidate.is_some() {
            proposal.targets.len()
        } else {
            0
        },
        "candidate_artifact": candidate.map(|candidate| candidate.artifact_path.as_str()),
    })
}

fn svg_editability_metrics(svg: &str) -> Result<EditabilityMetrics, FixtureError> {
    let tree = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default())
        .map_err(|err| FixtureError::Render(err.to_string()))?;
    let mut path_count = 0_u32;
    let mut node_count = 0_u32;
    collect_usvg_group_metrics(tree.root(), &mut path_count, &mut node_count);
    Ok(EditabilityMetrics {
        path_count: Some(path_count),
        node_count: Some(node_count),
    })
}

fn collect_usvg_group_metrics(group: &usvg::Group, path_count: &mut u32, node_count: &mut u32) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => {
                collect_usvg_group_metrics(group, path_count, node_count);
            }
            usvg::Node::Path(path) => {
                *path_count = path_count.saturating_add(1);
                *node_count = node_count
                    .saturating_add(saturating_usize_to_u32(path.data().segments().count()));
            }
            usvg::Node::Image(_) | usvg::Node::Text(_) => {
                *path_count = path_count.saturating_add(1);
                *node_count = node_count.saturating_add(1);
            }
        }
    }
}

fn saturating_usize_to_u32(value: usize) -> u32 {
    value.min(u32::MAX as usize) as u32
}

fn ai_proposal_required_scoring() -> Vec<&'static str> {
    vec![
        "renderer_verified_render_delta",
        "topology_recovery_delta",
        "editability_cost_delta",
        "target_geometry_verification",
    ]
}

fn render_metric_delta(before: Option<f64>, after: Option<f64>) -> Option<f64> {
    Some(after? - before?)
}

fn optional_u32_delta(before: Option<u32>, after: Option<u32>) -> Option<i64> {
    Some(i64::from(after?) - i64::from(before?))
}

fn editability_cost_from_metrics(metrics: &EditabilityMetrics) -> Option<u32> {
    let node_count = metrics.node_count?;
    let path_count = metrics.path_count?;
    Some(node_count + (path_count * 4))
}

fn not_vectorized_warning() -> Warning {
    Warning {
        code: "vectorization_not_implemented".to_owned(),
        message:
            "Evaluator compared source.svg against the fixture raster; vectorization is not implemented yet."
                .to_owned(),
    }
}

fn missing_baseline_gate_warning() -> Warning {
    Warning {
        code: "baseline_vectorization_gates_missing".to_owned(),
        message:
            "Baseline vectorization was compared against the fixture raster, but the fixture has no baseline_vectorize gates."
                .to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderComparison {
    pub metrics: RenderMetrics,
    pub topology_metrics: TopologyMetrics,
    pub artifacts: Vec<ArtifactRef>,
}

struct BaselineVectorizationComparison {
    metrics: RenderMetrics,
    topology_metrics: TopologyMetrics,
    editability_metrics: EditabilityMetrics,
    artifacts: Vec<ArtifactRef>,
}

fn compare_baseline_vectorization(
    bundle: &FixtureBundle,
    artifacts_dir: Option<&Path>,
) -> Result<BaselineVectorizationComparison, FixtureError> {
    let input =
        bundle.manifest.inputs.first().ok_or_else(|| {
            FixtureError::MissingArtifact("fixture has no raster inputs".to_owned())
        })?;
    let input_path = bundle.base_path.join(&input.path);
    let background = parse_optional_background(input.background.as_deref())?;
    let vectorization = crate::vectorize::vectorize_visible_alpha_baseline_with_options(
        &input_path,
        crate::vectorize::VectorizeOptions {
            background,
            color_tolerance: 8,
            ..crate::vectorize::VectorizeOptions::default()
        },
    )
    .map_err(|err| FixtureError::Render(err.to_string()))?;
    let comparison_artifacts_dir = artifacts_dir.map(|dir| dir.join("baseline-vector"));
    let comparison = compare_svg_to_raster(
        &vectorization.svg,
        &input_path,
        comparison_artifacts_dir.as_deref(),
        background,
    )?;

    let mut artifacts = comparison.artifacts;
    if let Some(artifacts_dir) = artifacts_dir {
        fs::create_dir_all(artifacts_dir)?;
        let svg_path = artifacts_dir.join("baseline-vector.svg");
        fs::write(&svg_path, &vectorization.svg)?;
        artifacts.push(ArtifactRef {
            kind: crate::schema::ArtifactKind::VectorizedSvg,
            path: svg_path.display().to_string(),
            width: Some(input.width),
            height: Some(input.height),
            sha256: None,
        });
    }

    Ok(BaselineVectorizationComparison {
        metrics: comparison.metrics,
        topology_metrics: comparison.topology_metrics,
        editability_metrics: EditabilityMetrics {
            path_count: Some(vectorization.path_count),
            node_count: Some(vectorization.node_count),
        },
        artifacts,
    })
}

pub fn compare_svg_to_raster(
    svg: &str,
    raster_path: impl AsRef<Path>,
    artifacts_dir: Option<&Path>,
    background: Option<[u8; 3]>,
) -> Result<RenderComparison, FixtureError> {
    let source = image::open(raster_path.as_ref())
        .map_err(|err| FixtureError::Render(err.to_string()))?
        .to_rgba8();
    let (width, height) = source.dimensions();
    let rendered = render_svg_to_rgba(svg, width, height)?;
    let rendered_for_comparison = background
        .map(|background| composite_rgba_over_background(&rendered, background))
        .unwrap_or_else(|| rendered.clone());
    let source_bytes = source.as_raw();
    let metrics = compare_rgba(source_bytes, &rendered_for_comparison, width, height);
    let topology_metrics = topology_metrics_from_rgba(&rendered, width, height);
    let mut artifacts = vec![];

    if let Some(artifacts_dir) = artifacts_dir {
        artifacts = write_render_comparison_artifacts(
            artifacts_dir,
            "rendered-vector.png",
            source_bytes,
            &rendered_for_comparison,
            width,
            height,
        )?;
    }

    Ok(RenderComparison {
        metrics,
        topology_metrics,
        artifacts,
    })
}

fn compare_source_render(
    bundle: &FixtureBundle,
    artifacts_dir: Option<&Path>,
) -> Result<RenderComparison, FixtureError> {
    let input =
        bundle.manifest.inputs.first().ok_or_else(|| {
            FixtureError::MissingArtifact("fixture has no raster inputs".to_owned())
        })?;
    let source_svg = fs::read_to_string(bundle.base_path.join(&bundle.manifest.source_svg))?;
    let rendered = render_svg_to_rgba(&source_svg, input.width, input.height)?;
    let background = parse_optional_background(input.background.as_deref())?;
    let rendered_for_topology = background
        .map(|background| background_as_transparent(&rendered, background, 8))
        .unwrap_or_else(|| rendered.clone());
    let source = image::open(bundle.base_path.join(&input.path))
        .map_err(|err| FixtureError::Render(err.to_string()))?
        .to_rgba8();

    let source_bytes = source.as_raw();
    let metrics = compare_rgba(source_bytes, &rendered, input.width, input.height);
    let topology_metrics =
        topology_metrics_from_rgba(&rendered_for_topology, input.width, input.height);
    let mut artifacts = vec![];

    if let Some(artifacts_dir) = artifacts_dir {
        artifacts = write_render_comparison_artifacts(
            artifacts_dir,
            "rendered-source.png",
            source_bytes,
            &rendered,
            input.width,
            input.height,
        )?;
    }

    Ok(RenderComparison {
        metrics,
        topology_metrics,
        artifacts,
    })
}

fn composite_rgba_over_background(rgba: &[u8], background: [u8; 3]) -> Vec<u8> {
    let mut composited = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        let alpha = u16::from(pixel[3]);
        let inv_alpha = 255 - alpha;
        let red = (u16::from(pixel[0]) * alpha + u16::from(background[0]) * inv_alpha) / 255;
        let green = (u16::from(pixel[1]) * alpha + u16::from(background[1]) * inv_alpha) / 255;
        let blue = (u16::from(pixel[2]) * alpha + u16::from(background[2]) * inv_alpha) / 255;
        composited.extend_from_slice(&[red as u8, green as u8, blue as u8, 255]);
    }
    composited
}

fn background_as_transparent(rgba: &[u8], background: [u8; 3], tolerance: u8) -> Vec<u8> {
    let mut normalized = rgba.to_vec();
    for pixel in normalized.chunks_exact_mut(4) {
        if pixel[3] != 0
            && pixel[0].abs_diff(background[0]) <= tolerance
            && pixel[1].abs_diff(background[1]) <= tolerance
            && pixel[2].abs_diff(background[2]) <= tolerance
        {
            pixel[3] = 0;
        }
    }
    normalized
}

fn parse_optional_background(value: Option<&str>) -> Result<Option<[u8; 3]>, FixtureError> {
    value.map(parse_rgb_hex).transpose()
}

fn parse_rgb_hex(value: &str) -> Result<[u8; 3], FixtureError> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 {
        return Err(FixtureError::Render(
            "background must be a 6-digit RGB hex color".to_owned(),
        ));
    }
    let red = u8::from_str_radix(&value[0..2], 16)
        .map_err(|err| FixtureError::Render(format!("invalid red channel: {err}")))?;
    let green = u8::from_str_radix(&value[2..4], 16)
        .map_err(|err| FixtureError::Render(format!("invalid green channel: {err}")))?;
    let blue = u8::from_str_radix(&value[4..6], 16)
        .map_err(|err| FixtureError::Render(format!("invalid blue channel: {err}")))?;
    Ok([red, green, blue])
}

fn write_render_comparison_artifacts(
    artifacts_dir: &Path,
    rendered_name: &str,
    source: &[u8],
    rendered: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<ArtifactRef>, FixtureError> {
    fs::create_dir_all(artifacts_dir)?;
    let mut artifacts = vec![];
    let rendered_path = artifacts_dir.join(rendered_name);
    image::save_buffer_with_format(
        &rendered_path,
        rendered,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))?;
    artifacts.push(ArtifactRef {
        kind: crate::schema::ArtifactKind::RenderedRaster,
        path: rendered_path.display().to_string(),
        width: Some(width),
        height: Some(height),
        sha256: None,
    });

    let heatmap = diff_heatmap(source, rendered);
    let heatmap_path = artifacts_dir.join("pixel-diff-heatmap.png");
    image::save_buffer_with_format(
        &heatmap_path,
        &heatmap,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))?;
    artifacts.push(ArtifactRef {
        kind: crate::schema::ArtifactKind::Heatmap,
        path: heatmap_path.display().to_string(),
        width: Some(width),
        height: Some(height),
        sha256: None,
    });

    let edge_diff = edge_diff_image(source, rendered, width, height);
    let edge_diff_path = artifacts_dir.join("edge-diff.png");
    image::save_buffer_with_format(
        &edge_diff_path,
        &edge_diff,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|err| FixtureError::Render(err.to_string()))?;
    artifacts.push(ArtifactRef {
        kind: crate::schema::ArtifactKind::EdgeDiff,
        path: edge_diff_path.display().to_string(),
        width: Some(width),
        height: Some(height),
        sha256: None,
    });

    Ok(artifacts)
}

fn compare_rgba(source: &[u8], rendered: &[u8], width: u32, height: u32) -> RenderMetrics {
    debug_assert_eq!(source.len(), rendered.len());
    if source.is_empty() {
        return RenderMetrics::default();
    }

    let mut sum = 0.0;
    let mut local_max = 0.0;
    for (a, b) in source.chunks_exact(4).zip(rendered.chunks_exact(4)) {
        let pixel_error = rgba_pixel_error(a, b);
        sum += pixel_error;
        if pixel_error > local_max {
            local_max = pixel_error;
        }
    }

    let source_edges = edge_map(source, width, height);
    let rendered_edges = edge_map(rendered, width, height);
    let edge_error = tolerant_edge_error(&source_edges, &rendered_edges, width, height, 1);

    let pixel_count = (source.len() / 4) as f64;
    RenderMetrics {
        pixel_error: Some(sum / pixel_count),
        edge_error: Some(edge_error),
        local_max_error: Some(local_max),
    }
}

fn topology_metrics_from_rgba(rgba: &[u8], width: u32, height: u32) -> TopologyMetrics {
    TopologyMetrics {
        connected_components_expected: None,
        connected_components_actual: Some(count_alpha_components(rgba, width, height, true)),
        holes_expected: None,
        holes_actual: Some(count_alpha_holes(rgba, width, height)),
    }
}

fn count_alpha_components(rgba: &[u8], width: u32, height: u32, visible: bool) -> u32 {
    let width = width as usize;
    let height = height as usize;
    let mut visited = vec![false; width * height];
    let mut components = 0_u32;

    for y in 0..height {
        for x in 0..width {
            let start = y * width + x;
            if visited[start] || alpha_is_visible(rgba, start) != visible {
                continue;
            }
            components += 1;
            flood_alpha_component(rgba, width, height, visible, start, &mut visited);
        }
    }

    components
}

fn count_alpha_holes(rgba: &[u8], width: u32, height: u32) -> u32 {
    let width = width as usize;
    let height = height as usize;
    let mut visited = vec![false; width * height];
    let mut holes = 0_u32;

    for y in 0..height {
        for x in 0..width {
            let start = y * width + x;
            if visited[start] || alpha_is_visible(rgba, start) {
                continue;
            }
            if flood_alpha_component(rgba, width, height, false, start, &mut visited) {
                holes += 1;
            }
        }
    }

    holes
}

fn flood_alpha_component(
    rgba: &[u8],
    width: usize,
    height: usize,
    visible: bool,
    start: usize,
    visited: &mut [bool],
) -> bool {
    let mut touches_border = false;
    let mut queue = VecDeque::new();
    visited[start] = true;
    queue.push_back(start);

    while let Some(index) = queue.pop_front() {
        let x = index % width;
        let y = index / width;
        touches_border |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;

        let neighbors = [
            x.checked_sub(1).map(|nx| y * width + nx),
            (x + 1 < width).then_some(y * width + x + 1),
            y.checked_sub(1).map(|ny| ny * width + x),
            (y + 1 < height).then_some((y + 1) * width + x),
        ];

        for neighbor in neighbors.into_iter().flatten() {
            if !visited[neighbor] && alpha_is_visible(rgba, neighbor) == visible {
                visited[neighbor] = true;
                queue.push_back(neighbor);
            }
        }
    }

    !touches_border
}

fn alpha_is_visible(rgba: &[u8], pixel_index: usize) -> bool {
    rgba[pixel_index * 4 + 3] != 0
}

fn rgba_pixel_error(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0;
    for channel in 0..4 {
        let delta = f64::from(a[channel]) - f64::from(b[channel]);
        sum += delta.abs() / 255.0;
    }
    sum / 4.0
}

fn diff_heatmap(source: &[u8], rendered: &[u8]) -> Vec<u8> {
    let mut image = Vec::with_capacity(source.len());
    for (a, b) in source.chunks_exact(4).zip(rendered.chunks_exact(4)) {
        let error = (rgba_pixel_error(a, b) * 255.0).round() as u8;
        image.extend_from_slice(&[error, 0, 255u8.saturating_sub(error), 255]);
    }
    image
}

fn edge_diff_image(source: &[u8], rendered: &[u8], width: u32, height: u32) -> Vec<u8> {
    let source_edges = edge_map(source, width, height);
    let rendered_edges = edge_map(rendered, width, height);
    let mut image = Vec::with_capacity(source.len());

    for (source_edge, rendered_edge) in source_edges.iter().zip(rendered_edges.iter()) {
        let diff = source_edge.abs_diff(*rendered_edge);
        image.extend_from_slice(&[diff, 0, 255u8.saturating_sub(diff), 255]);
    }

    image
}

fn edge_map(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let width = width as usize;
    let height = height as usize;
    let mut luma = Vec::with_capacity(width * height);
    for pixel in rgba.chunks_exact(4) {
        let rgb = (u16::from(pixel[0]) + u16::from(pixel[1]) + u16::from(pixel[2])) / 3;
        let alpha = u16::from(pixel[3]);
        luma.push(((rgb * alpha) / 255) as u8);
    }

    let mut edges = vec![0; width * height];
    if width < 3 || height < 3 {
        return edges;
    }

    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            let idx = y * width + x;
            let left = i16::from(luma[idx - 1]);
            let right = i16::from(luma[idx + 1]);
            let up = i16::from(luma[idx - width]);
            let down = i16::from(luma[idx + width]);
            let gradient = ((right - left).abs() + (down - up).abs()).min(255) as u8;
            edges[idx] = gradient;
        }
    }

    edges
}

fn tolerant_edge_error(
    source_edges: &[u8],
    rendered_edges: &[u8],
    width: u32,
    height: u32,
    radius: usize,
) -> f64 {
    debug_assert_eq!(source_edges.len(), rendered_edges.len());
    if source_edges.is_empty() {
        return 0.0;
    }

    let (source_missed, source_total) =
        directional_edge_miss(source_edges, rendered_edges, width, height, radius);
    let (rendered_missed, rendered_total) =
        directional_edge_miss(rendered_edges, source_edges, width, height, radius);
    let total = source_total + rendered_total;

    if total == 0.0 {
        0.0
    } else {
        (source_missed + rendered_missed) / total
    }
}

fn directional_edge_miss(
    source_edges: &[u8],
    target_edges: &[u8],
    width: u32,
    height: u32,
    radius: usize,
) -> (f64, f64) {
    let width = width as usize;
    let height = height as usize;
    let mut total_edge = 0.0;
    let mut missed_edge = 0.0;

    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let source = source_edges[index];
            if source == 0 {
                continue;
            }

            let matched = max_edge_in_neighborhood(target_edges, width, height, x, y, radius);
            total_edge += f64::from(source) / 255.0;
            missed_edge += f64::from(source.saturating_sub(matched)) / 255.0;
        }
    }

    (missed_edge, total_edge)
}

fn max_edge_in_neighborhood(
    edges: &[u8],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    radius: usize,
) -> u8 {
    let min_x = x.saturating_sub(radius);
    let max_x = (x + radius).min(width.saturating_sub(1));
    let min_y = y.saturating_sub(radius);
    let max_y = (y + radius).min(height.saturating_sub(1));
    let mut max_edge = 0;

    for ny in min_y..=max_y {
        for nx in min_x..=max_x {
            max_edge = max_edge.max(edges[ny * width + nx]);
        }
    }

    max_edge
}

fn evaluate_metric_gates(gates: &[MetricGate], report: &EvaluationReport) -> Vec<MetricGateResult> {
    gates
        .iter()
        .map(|gate| evaluate_metric_gate(gate, report))
        .collect()
}

fn gates_for_family(gates: &[MetricGate], family: &str) -> Vec<MetricGate> {
    gates
        .iter()
        .filter(|gate| gate.family == family)
        .cloned()
        .collect()
}

fn gates_excluding_family(gates: &[MetricGate], family: &str) -> Vec<MetricGate> {
    gates
        .iter()
        .filter(|gate| gate.family != family)
        .cloned()
        .collect()
}

fn evaluate_metric_gate(gate: &MetricGate, report: &EvaluationReport) -> MetricGateResult {
    let actual = metric_value(&gate.metric, report);
    let status = match (actual, gate.value) {
        (Some(actual), Some(expected)) => {
            if metric_passes(actual, expected, &gate.direction) {
                MetricGateStatus::Passed
            } else {
                MetricGateStatus::Failed
            }
        }
        _ => MetricGateStatus::Skipped,
    };

    let message = match status {
        MetricGateStatus::Passed => "metric satisfied expected gate".to_owned(),
        MetricGateStatus::Failed => "metric violated expected gate".to_owned(),
        MetricGateStatus::Skipped => {
            "metric gate skipped because actual or expected value is unavailable".to_owned()
        }
    };

    MetricGateResult {
        metric: gate.metric.clone(),
        direction: gate.direction.clone(),
        expected: gate.value,
        actual,
        blocking: gate.blocking,
        status,
        message,
    }
}

fn metric_value(metric: &str, report: &EvaluationReport) -> Option<f64> {
    match metric {
        "pixel_error" => report.render_metrics.pixel_error,
        "edge_error" => report.render_metrics.edge_error,
        "local_max_error" => report.render_metrics.local_max_error,
        "primitive_recovery" => report.primitive_metrics.primitive_recovery,
        "connected_components" | "connected_components_actual" => report
            .topology_metrics
            .connected_components_actual
            .map(f64::from),
        "holes" | "holes_actual" => report.topology_metrics.holes_actual.map(f64::from),
        "path_count" => report.editability_metrics.path_count.map(f64::from),
        "node_count" => report.editability_metrics.node_count.map(f64::from),
        "render_calls" => Some(f64::from(report.timing.render_calls)),
        _ => None,
    }
}

fn metric_passes(actual: f64, expected: f64, direction: &MetricDirection) -> bool {
    match direction {
        MetricDirection::Max => actual <= expected,
        MetricDirection::Min => actual >= expected,
        MetricDirection::Equal => (actual - expected).abs() <= f64::EPSILON,
    }
}

impl TopologyMetrics {
    pub fn from_ground_truth(ground_truth: &GroundTruth) -> Self {
        Self {
            connected_components_expected: Some(ground_truth.topology.connected_components),
            connected_components_actual: None,
            holes_expected: Some(ground_truth.topology.holes),
            holes_actual: None,
        }
    }

    pub fn with_actual(mut self, actual: TopologyMetrics) -> Self {
        self.connected_components_actual = actual.connected_components_actual;
        self.holes_actual = actual.holes_actual;
        self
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
            base_path: std::path::PathBuf::new(),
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

    #[test]
    fn imports_ai_proposal_bundle_as_report_only_metrics() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-ai-proposal-eval-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let bundle_path = dir.join("ai_proposals.json");
        let bundle = crate::schema::AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: crate::schema::AiProposalProvider {
                name: "deterministic-test-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![crate::schema::AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: crate::schema::AiProposalType::Grouping,
                source: crate::schema::AiProposalSource::Deterministic,
                confidence: Some(0.8),
                targets: vec![crate::schema::CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: crate::schema::CorrectionTargetKind::Mask,
                }],
                artifacts: vec![],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };
        fs::write(&bundle_path, serde_json::to_string_pretty(&bundle).unwrap()).unwrap();

        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics = RenderMetrics {
            pixel_error: Some(0.01),
            edge_error: Some(0.02),
            local_max_error: Some(0.03),
        };
        report.topology_metrics.connected_components_actual = Some(1);
        report.topology_metrics.holes_actual = Some(0);
        report.editability_metrics = EditabilityMetrics {
            path_count: Some(2),
            node_count: Some(8),
        };
        apply_ai_proposal_bundle(
            &mut report,
            &bundle_path,
            AiProposalScoringContext {
                input_path: Path::new("unused.png"),
                background: None,
                gates: &[],
            },
        )
        .unwrap();

        assert!(report.ai_proposal_metrics.enabled);
        assert_eq!(report.ai_proposal_metrics.accepted, 0);
        assert_eq!(report.ai_proposal_metrics.rejected, 1);
        assert_eq!(report.artifacts[0].kind, ArtifactKind::AiProposalBundle);
        assert_eq!(
            report.metadata["ai_proposal_provider"]["name"],
            "deterministic-test-provider"
        );
        assert_eq!(
            report.metadata["ai_ablation"]["mode"],
            "report_only_rejected_proposals"
        );
        assert_eq!(
            report.metadata["ai_ablation"]["deterministic_only"]["passed"],
            true
        );
        assert_eq!(
            report.metadata["ai_ablation"]["scoring_status"]["implemented"],
            true
        );
        assert_eq!(
            report.metadata["ai_ablation"]["scoring_status"]["acceptance_enabled"],
            true
        );
        assert_eq!(
            report.metadata["ai_ablation"]["scoring_status"]["criteria"][0],
            "renderer_verified_render_delta"
        );
        assert_eq!(
            report.metadata["ai_ablation"]["deterministic_plus_ai"]["rejected"],
            1
        );
        assert_eq!(
            report.metadata["ai_ablation"]["delta"]["accepted_proposals"],
            0
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["proposal_id"],
            "proposal_000"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["target_kinds"][0]["name"],
            "mask"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["target_kinds"][0]["count"],
            1
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["artifact_kinds"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["decision"],
            "rejected"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["rejection_reason"],
            "proposal_has_no_applied_candidate"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["proposal_effect"],
            "not_applied_report_only"
        );
        assert_eq!(report.metadata["ai_proposal_summary"]["proposal_count"], 1);
        assert_eq!(
            report.metadata["ai_proposal_summary"]["proposal_types"][0]["name"],
            "grouping"
        );
        assert_eq!(
            report.metadata["ai_proposal_summary"]["proposal_sources"][0]["name"],
            "deterministic"
        );
        assert_eq!(
            report.metadata["ai_proposal_summary"]["target_kinds"][0]["name"],
            "mask"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["renderer_verified_render_delta"]
                ["status"],
            "measured"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["renderer_verified_render_delta"]
                ["delta"]["pixel_error"],
            0.0
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["topology_recovery_delta"]["delta"]
                ["holes_actual"],
            0
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["editability_cost_delta"]["baseline_cost"],
            16
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["editability_cost_delta"]["delta"],
            0
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["target_geometry_verification"]
                ["status"],
            "failed_missing_candidate_geometry_artifact"
        );

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn accepts_ai_proposal_candidate_svg_when_renderer_verified() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-ai-proposal-candidate-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let candidate_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4" fill="#ff0000"/></svg>"##;
        let rendered = render_svg_to_rgba(candidate_svg, 4, 4).unwrap();
        let input_path = dir.join("input.png");
        image::save_buffer_with_format(
            &input_path,
            &rendered,
            4,
            4,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        let candidate_path = dir.join("candidate.svg");
        fs::write(&candidate_path, candidate_svg).unwrap();
        let bundle_path = dir.join("ai_proposals.json");
        let bundle = crate::schema::AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input.png".to_owned(),
            provider: crate::schema::AiProposalProvider {
                name: "deterministic-test-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![crate::schema::AiProposal {
                proposal_id: "proposal_svg_000".to_owned(),
                proposal_type: crate::schema::AiProposalType::Repair,
                source: crate::schema::AiProposalSource::Deterministic,
                confidence: Some(0.9),
                targets: vec![crate::schema::CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: crate::schema::CorrectionTargetKind::Mask,
                }],
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::VectorizedSvg,
                    path: "candidate.svg".to_owned(),
                    width: Some(4),
                    height: Some(4),
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };
        fs::write(&bundle_path, serde_json::to_string_pretty(&bundle).unwrap()).unwrap();

        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics = RenderMetrics {
            pixel_error: Some(0.5),
            edge_error: Some(0.5),
            local_max_error: Some(0.5),
        };
        report.topology_metrics.connected_components_actual = Some(2);
        report.topology_metrics.holes_actual = Some(1);
        report.editability_metrics = EditabilityMetrics {
            path_count: Some(10),
            node_count: Some(100),
        };
        let gates = vec![
            MetricGate {
                metric: "pixel_error".to_owned(),
                direction: MetricDirection::Max,
                value: Some(0.0),
                family: "visual".to_owned(),
                blocking: true,
            },
            MetricGate {
                metric: "connected_components_actual".to_owned(),
                direction: MetricDirection::Equal,
                value: Some(1.0),
                family: "topology".to_owned(),
                blocking: true,
            },
        ];

        apply_ai_proposal_bundle(
            &mut report,
            &bundle_path,
            AiProposalScoringContext {
                input_path: &input_path,
                background: None,
                gates: &gates,
            },
        )
        .unwrap();

        assert_eq!(report.ai_proposal_metrics.accepted, 1);
        assert_eq!(report.ai_proposal_metrics.rejected, 0);
        assert_eq!(report.ai_proposal_metrics.harmful, 0);
        assert_eq!(
            report.metadata["ai_ablation"]["mode"],
            "verified_candidate_svg_proposals"
        );
        assert_eq!(
            report.metadata["ai_ablation"]["deterministic_plus_ai"]["passed"],
            true
        );
        assert_eq!(report.metadata["ai_ablation"]["delta"]["pixel_error"], -0.5);
        assert_eq!(
            report.metadata["ai_ablation"]["delta"]["connected_components_actual"],
            -1
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["decision"],
            "accepted"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["artifact_kinds"][0]["name"],
            "vectorized_svg"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["artifact_kinds"][0]["count"],
            1
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["target_geometry_verification"]
                ["status"],
            "verified_candidate_svg_artifact"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["scoring"]["editability_cost_delta"]["candidate_path_count"],
            1
        );

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn marks_ai_proposal_candidate_svg_harmful_when_render_worsens() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-ai-proposal-harmful-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let input_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4" fill="#ff0000"/></svg>"##;
        let candidate_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4"><rect width="4" height="4" fill="#0000ff"/></svg>"##;
        let rendered = render_svg_to_rgba(input_svg, 4, 4).unwrap();
        let input_path = dir.join("input.png");
        image::save_buffer_with_format(
            &input_path,
            &rendered,
            4,
            4,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        let candidate_path = dir.join("candidate.svg");
        fs::write(&candidate_path, candidate_svg).unwrap();
        let bundle_path = dir.join("ai_proposals.json");
        let bundle = crate::schema::AiProposalBundle {
            schema_version: default_schema_version(),
            input_id: "input.png".to_owned(),
            provider: crate::schema::AiProposalProvider {
                name: "deterministic-test-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![crate::schema::AiProposal {
                proposal_id: "proposal_svg_bad".to_owned(),
                proposal_type: crate::schema::AiProposalType::Repair,
                source: crate::schema::AiProposalSource::Deterministic,
                confidence: Some(0.9),
                targets: vec![crate::schema::CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: crate::schema::CorrectionTargetKind::Mask,
                }],
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::VectorizedSvg,
                    path: "candidate.svg".to_owned(),
                    width: Some(4),
                    height: Some(4),
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            artifacts: vec![],
            metadata: Metadata::new(),
        };
        fs::write(&bundle_path, serde_json::to_string_pretty(&bundle).unwrap()).unwrap();

        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics = RenderMetrics {
            pixel_error: Some(0.0),
            edge_error: Some(0.0),
            local_max_error: Some(0.0),
        };
        report.topology_metrics.connected_components_actual = Some(1);
        report.topology_metrics.holes_actual = Some(0);
        report.editability_metrics = EditabilityMetrics {
            path_count: Some(10),
            node_count: Some(100),
        };

        apply_ai_proposal_bundle(
            &mut report,
            &bundle_path,
            AiProposalScoringContext {
                input_path: &input_path,
                background: None,
                gates: &[],
            },
        )
        .unwrap();

        assert_eq!(report.ai_proposal_metrics.accepted, 0);
        assert_eq!(report.ai_proposal_metrics.rejected, 0);
        assert_eq!(report.ai_proposal_metrics.harmful, 1);
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["decision"],
            "harmful"
        );
        assert_eq!(
            report.metadata["ai_proposal_decisions"][0]["decision_reason"],
            "candidate_worsens_render_metrics"
        );
        assert_eq!(report.metadata["ai_proposal_decisions"][0]["harmful"], true);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rgba_comparison_is_zero_for_identical_pixels() {
        let pixels = vec![0, 10, 20, 255, 100, 110, 120, 255];
        let metrics = compare_rgba(&pixels, &pixels, 2, 1);
        assert_eq!(metrics.pixel_error, Some(0.0));
        assert_eq!(metrics.edge_error, Some(0.0));
        assert_eq!(metrics.local_max_error, Some(0.0));
    }

    #[test]
    fn topology_metrics_count_components_and_holes() {
        let alpha = [255, 255, 255, 255, 0, 255, 255, 255, 255];
        let rgba = rgba_from_alpha(&alpha);
        let metrics = topology_metrics_from_rgba(&rgba, 3, 3);
        assert_eq!(metrics.connected_components_actual, Some(1));
        assert_eq!(metrics.holes_actual, Some(1));
    }

    #[test]
    fn topology_metric_gate_reads_actual_holes() {
        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.topology_metrics.holes_actual = Some(1);
        let gate = MetricGate {
            metric: "holes_actual".to_owned(),
            direction: MetricDirection::Equal,
            value: Some(1.0),
            family: "topology".to_owned(),
            blocking: true,
        };

        let result = evaluate_metric_gate(&gate, &report);
        assert_eq!(result.status, MetricGateStatus::Passed);
        assert_eq!(result.actual, Some(1.0));
    }

    #[test]
    fn heatmap_marks_different_pixels() {
        let source = vec![0, 0, 0, 255];
        let rendered = vec![255, 255, 255, 255];
        let heatmap = diff_heatmap(&source, &rendered);
        assert_eq!(heatmap, vec![191, 0, 64, 255]);
    }

    #[test]
    fn tolerant_edge_error_accepts_one_pixel_edge_shift() {
        let source = vec![0, 0, 255, 0, 0];
        let rendered = vec![0, 0, 0, 255, 0];
        assert_eq!(tolerant_edge_error(&source, &rendered, 5, 1, 1), 0.0);
    }

    #[test]
    fn tolerant_edge_error_rejects_missing_edges() {
        let source = vec![0, 0, 255, 0, 0];
        let rendered = vec![0, 0, 0, 0, 0];
        assert_eq!(tolerant_edge_error(&source, &rendered, 5, 1, 1), 1.0);
    }

    #[test]
    fn metric_gate_passes_max_threshold() {
        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics.pixel_error = Some(0.0);
        let gate = MetricGate {
            metric: "pixel_error".to_owned(),
            direction: MetricDirection::Max,
            value: Some(0.0),
            family: "visual".to_owned(),
            blocking: true,
        };

        let result = evaluate_metric_gate(&gate, &report);
        assert_eq!(result.status, MetricGateStatus::Passed);
    }

    #[test]
    fn metric_gate_fails_blocking_threshold() {
        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics.pixel_error = Some(0.5);
        let gate = MetricGate {
            metric: "pixel_error".to_owned(),
            direction: MetricDirection::Max,
            value: Some(0.1),
            family: "visual".to_owned(),
            blocking: true,
        };

        let result = evaluate_metric_gate(&gate, &report);
        assert_eq!(result.status, MetricGateStatus::Failed);
    }

    #[test]
    fn metric_gate_skips_missing_threshold() {
        let mut report = EvaluationReport::empty_for_fixture(&test_bundle(), Duration::ZERO);
        report.render_metrics.pixel_error = Some(0.0);
        let gate = MetricGate {
            metric: "pixel_error".to_owned(),
            direction: MetricDirection::Max,
            value: None,
            family: "visual".to_owned(),
            blocking: true,
        };

        let result = evaluate_metric_gate(&gate, &report);
        assert_eq!(result.status, MetricGateStatus::Skipped);
    }

    fn test_bundle() -> FixtureBundle {
        FixtureBundle {
            base_path: std::path::PathBuf::new(),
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
        }
    }

    fn rgba_from_alpha(alpha: &[u8]) -> Vec<u8> {
        alpha
            .iter()
            .flat_map(|value| [31, 111, 235, *value])
            .collect()
    }
}
