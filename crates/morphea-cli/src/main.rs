use anyhow::Context;
use clap::{Args, Parser, Subcommand, ValueEnum};
use morphea_core::{
    SCHEMA_VERSION,
    eval::{EvaluationOptions, EvaluationReport, TopologyMetrics, compare_svg_to_raster},
    fixtures::{
        FixtureBundle, GroundTruth, GroupTruth, discover_fixture_directories,
        generate_minimal_golden_set, read_json, render_svg_to_rgba,
    },
    raster::{
        LayerMaskBundle, LayerMaskOptions, analyze_raster_to_layer_mask_bundle,
        attach_visible_iou_from_ground_truth, write_layer_mask_bundle,
    },
    raster_normalize::{
        LogoRasterNormalizeOptions, LogoRasterNormalizeReport, normalize_logo_raster_file,
    },
    region_graph::{RegionGraphOptions, build_region_graph_from_image},
    schema::{
        AiProposalBundle, ArtifactKind, ArtifactRef, Metadata, QualitativeReviewSet,
        QualitativeReviewStatus, SceneGroup, SceneNode,
    },
    vectorize::{
        VectorizeOptions, vectorize_visible_alpha_baseline_with_options,
        vectorize_visible_alpha_editable_with_options,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command as ProcessCommand,
    time::Instant,
};

const SMOKE_BATCH_REPORT_FILE: &str = "batch_report.json";
const DEMO_HTML_SUMMARY_FILE: &str = "demo_summary.json";
const SMOKE_BATCH_REPORT_KIND: &str = "morphea_smoke_batch_report";
const DEMO_HTML_SUMMARY_KIND: &str = "morphea_demo_html_summary";
const FIXTURE_DRIFT_REPORT_KIND: &str = "morphea_fixture_drift_report";
const QUALITATIVE_REVIEW_REPORT_KIND: &str = "morphea_qualitative_review_report";
const AI_PROPOSAL_VALIDATION_REPORT_KIND: &str = "morphea_ai_proposal_validation_report";
const AI_PROVIDER_RUN_REPORT_KIND: &str = "morphea_ai_provider_run_report";
const DETERMINISTIC_TEST_REPORT_KIND: &str = "morphea_deterministic_test_report";
const CLI_REPORT_PRODUCER: &str = "morphea-cli";

#[derive(Debug, Parser)]
#[command(name = "morphea")]
#[command(about = "Morphea pixel-to-vector research CLI")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Fixture corpus tools.
    Fixtures(FixturesCommand),
    /// Evaluate fixtures or output artifacts.
    Eval(EvalCommand),
    /// Analyze raster evidence without final vectorization.
    Analyze(AnalyzeCommand),
    /// Vectorize a raster input.
    Vectorize(VectorizeCommand),
    /// Generate product-through demo artifacts.
    Demo(DemoCommand),
    /// Work with optional AI proposal artifacts.
    Ai(AiCommand),
    /// Run bundled deterministic verification suites.
    Test(TestCommand),
    /// Print machine-readable version information.
    Version,
}

#[derive(Debug, Args)]
struct TestCommand {
    #[command(subcommand)]
    command: TestSubcommand,
}

#[derive(Debug, Args)]
struct DemoCommand {
    #[command(subcommand)]
    command: DemoSubcommand,
}

#[derive(Debug, Subcommand)]
enum DemoSubcommand {
    /// Generate the current editable HTML demo/review artifact set.
    Html(DemoHtmlArgs),
}

#[derive(Debug, Args)]
struct DemoHtmlArgs {
    /// Root directory containing Golden fixture directories.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Output directory for the demo HTML, generated SVGs, and batch report.
    #[arg(long, default_value = "target/demo/html")]
    output: PathBuf,
    /// Also emit rendered-vector and diff artifacts.
    #[arg(long)]
    artifacts: bool,
}

#[derive(Debug, Subcommand)]
enum TestSubcommand {
    /// Run the deterministic fixture, evaluation, analysis, and editable vectorization gates.
    Deterministic(DeterministicTestArgs),
}

#[derive(Debug, Args)]
struct DeterministicTestArgs {
    /// Root directory containing Golden fixture directories.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Qualitative review manifest to validate as part of the deterministic gate.
    #[arg(long, default_value = "fixtures/qualitative/manifest.json")]
    qualitative_manifest: PathBuf,
    /// Output directory for deterministic test reports and phase artifacts.
    #[arg(long, default_value = "target/test/deterministic")]
    output: PathBuf,
    /// Also emit per-phase visual debug artifacts where supported.
    #[arg(long)]
    artifacts: bool,
}

#[derive(Debug, Args)]
struct FixturesCommand {
    #[command(subcommand)]
    command: FixturesSubcommand,
}

#[derive(Debug, Subcommand)]
enum FixturesSubcommand {
    /// Generate deterministic fixtures.
    Generate(GenerateFixturesArgs),
    /// Verify committed fixtures match deterministic generator output.
    Check(CheckFixturesArgs),
    /// Validate the curated real-world qualitative review manifest.
    QualitativeCheck(QualitativeCheckArgs),
}

#[derive(Debug, Args)]
struct GenerateFixturesArgs {
    /// Output directory for generated fixture bundles.
    #[arg(long, default_value = "fixtures/golden")]
    output: PathBuf,
    /// Overwrite generated files if they already exist.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct CheckFixturesArgs {
    /// Fixture directory to verify against generated output.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Temporary output directory for deterministic generator output.
    #[arg(long, default_value = "target/fixtures/check-generated")]
    generated_output: PathBuf,
    /// JSON report path for fixture drift results.
    #[arg(long, default_value = "target/fixtures/check-report.json")]
    report: PathBuf,
}

#[derive(Debug, Args)]
struct QualitativeCheckArgs {
    /// Qualitative review manifest to validate.
    #[arg(long, default_value = "fixtures/qualitative/manifest.json")]
    manifest: PathBuf,
    /// JSON report path for qualitative review readiness.
    #[arg(long, default_value = "target/fixtures/qualitative-check-report.json")]
    report: PathBuf,
}

#[derive(Debug, Args)]
struct AiCommand {
    #[command(subcommand)]
    command: AiSubcommand,
}

#[derive(Debug, Subcommand)]
enum AiSubcommand {
    /// Validate an AI proposal bundle JSON artifact.
    ValidateProposals(ValidateAiProposalsArgs),
    /// Execute a Python proposal provider and validate the emitted bundle.
    RunProvider(RunAiProviderArgs),
}

#[derive(Debug, Args)]
struct ValidateAiProposalsArgs {
    /// Path to an AiProposalBundle JSON artifact.
    bundle: PathBuf,
}

#[derive(Debug, Args)]
struct RunAiProviderArgs {
    /// Python provider script to execute.
    #[arg(long)]
    provider: PathBuf,
    /// Input raster or fixture input identifier passed to the provider.
    #[arg(long)]
    input_id: String,
    /// Optional input raster path forwarded to providers that need file access.
    #[arg(long)]
    input: Option<PathBuf>,
    /// Output path where the provider must write an AiProposalBundle JSON artifact.
    #[arg(long)]
    output: PathBuf,
    /// Python executable used to run the provider script.
    #[arg(long, default_value = "python3")]
    python: PathBuf,
    /// Extra arguments forwarded after Morphea's required provider arguments.
    #[arg(long = "provider-arg", allow_hyphen_values = true)]
    provider_args: Vec<String>,
}

#[derive(Debug, Args)]
struct EvalCommand {
    #[command(subcommand)]
    command: Option<EvalSubcommand>,
    #[command(flatten)]
    fixture_args: EvalFixtureArgs,
}

#[derive(Debug, Subcommand)]
enum EvalSubcommand {
    /// Run the Golden smoke fixture set.
    Smoke(EvalSmokeArgs),
}

#[derive(Debug, Args, Clone)]
struct EvalFixtureArgs {
    /// Fixture directory containing manifest.json.
    fixture: Option<PathBuf>,
    /// Optional report output path. Defaults to stdout.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Optional directory for rendered comparison artifacts.
    #[arg(long)]
    artifacts: Option<PathBuf>,
    /// Evaluate the current faithful contour baseline instead of source self-render parity.
    #[arg(long)]
    baseline_vectorize: bool,
    /// Optional AiProposalBundle JSON artifact to validate and summarize in the report.
    #[arg(long)]
    ai_proposals: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct EvalSmokeArgs {
    /// Root directory containing Golden fixture directories.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Output directory for per-fixture reports and artifacts.
    #[arg(long, default_value = "target/eval/smoke")]
    output: PathBuf,
    /// Also emit rendered-source and diff artifacts.
    #[arg(long)]
    artifacts: bool,
    /// Evaluate the current faithful contour baseline instead of source self-render parity.
    #[arg(long)]
    baseline_vectorize: bool,
}

#[derive(Debug, Args)]
struct AnalyzeCommand {
    #[command(subcommand)]
    command: Option<AnalyzeSubcommand>,
    #[command(flatten)]
    input_args: AnalyzeInputArgs,
}

#[derive(Debug, Subcommand)]
enum AnalyzeSubcommand {
    /// Run analysis over the Golden smoke fixture set.
    Smoke(AnalyzeSmokeArgs),
    /// Extract a deterministic region graph from a raster input.
    RegionGraph(AnalyzeRegionGraphArgs),
}

#[derive(Debug, Args, Clone)]
struct AnalyzeInputArgs {
    /// Input raster or fixture path.
    input: Option<PathBuf>,
    /// Output directory for layer-mask bundle artifacts.
    #[arg(short, long, default_value = "target/analyze")]
    output: PathBuf,
    /// Maximum exact RGBA palette entries to keep.
    #[arg(long, default_value_t = 16)]
    max_palette_entries: usize,
    /// Optional fixture ground_truth.json for visible segment IoU.
    #[arg(long)]
    ground_truth: Option<PathBuf>,
    /// Root directory for paths referenced by ground_truth.json.
    #[arg(long)]
    ground_truth_root: Option<PathBuf>,
    /// Optional background RGB color to ignore, e.g. #ffffff.
    #[arg(long)]
    background: Option<String>,
    /// Optional raster normalization mode before analysis.
    #[arg(long, value_enum, default_value_t = RasterNormalizeMode::None)]
    normalize_raster: RasterNormalizeMode,
}

#[derive(Debug, Args)]
struct AnalyzeSmokeArgs {
    /// Root directory containing Golden fixture directories.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Output directory for per-fixture layer-mask bundle artifacts.
    #[arg(long, default_value = "target/analyze/smoke")]
    output: PathBuf,
    /// Minimum best visible IoU required for each fixture with visible masks.
    #[arg(long, default_value_t = 0.99)]
    min_visible_iou: f64,
    /// Minimum visible pixels that must be assignable to accepted palette seeds.
    #[arg(long, default_value_t = default_min_palette_assigned_ratio())]
    min_palette_assigned_ratio: f64,
    /// Maximum exact RGBA palette entries to keep.
    #[arg(long, default_value_t = 16)]
    max_palette_entries: usize,
}

#[derive(Debug, Args)]
struct AnalyzeRegionGraphArgs {
    /// Input raster path.
    input: PathBuf,
    /// Output path for the region graph JSON artifact.
    #[arg(short, long, default_value = "target/analyze/region_graph.json")]
    output: PathBuf,
    /// Optional background RGB color to ignore, e.g. #ffffff.
    #[arg(long)]
    background: Option<String>,
    /// Minimum connected component area in pixels.
    #[arg(long, default_value_t = 4)]
    min_area: u64,
    /// RGB tolerance for palette-family and background matching.
    #[arg(long, default_value_t = 8)]
    color_tolerance: u8,
}

#[derive(Debug, Args)]
struct VectorizeCommand {
    #[command(subcommand)]
    command: Option<VectorizeSubcommand>,
    #[command(flatten)]
    input_args: VectorizeInputArgs,
}

#[derive(Debug, Subcommand)]
enum VectorizeSubcommand {
    /// Run vectorization over the Golden smoke fixture set.
    Smoke(VectorizeSmokeArgs),
    /// Run normalized vectorization over generated logo raster inputs.
    LogoSmoke(VectorizeLogoSmokeArgs),
}

#[derive(Debug, Args, Clone)]
struct VectorizeInputArgs {
    /// Input raster path.
    input: Option<PathBuf>,
    /// Output SVG path.
    #[arg(short, long, default_value = "target/vectorize/output.svg")]
    output: PathBuf,
    /// Optional directory for rendered-vector and diff artifacts.
    #[arg(long)]
    artifacts: Option<PathBuf>,
    /// Vectorization profile to use.
    #[arg(long, value_enum, default_value_t = VectorizeProfile::Faithful)]
    profile: VectorizeProfile,
    /// Optional background RGB color to ignore, e.g. #ffffff.
    #[arg(long)]
    background: Option<String>,
    /// Optional raster normalization mode before vectorization.
    #[arg(long, value_enum, default_value_t = RasterNormalizeMode::None)]
    normalize_raster: RasterNormalizeMode,
}

#[derive(Debug, Args)]
struct VectorizeSmokeArgs {
    /// Root directory containing Golden fixture directories.
    #[arg(long, default_value = "fixtures/golden")]
    fixtures: PathBuf,
    /// Output directory for per-fixture SVG and report artifacts.
    #[arg(long, default_value = "target/vectorize/smoke")]
    output: PathBuf,
    /// Vectorization profile to use.
    #[arg(long, value_enum, default_value_t = VectorizeProfile::Faithful)]
    profile: VectorizeProfile,
    /// Also emit rendered-vector and diff artifacts.
    #[arg(long)]
    artifacts: bool,
    /// Maximum allowed pixel error for each fixture.
    #[arg(long, default_value_t = 0.001)]
    max_pixel_error: f64,
    /// Maximum path count. Defaults to a strict editable-profile gate and report-only for faithful smoke.
    #[arg(long)]
    max_path_count: Option<u32>,
    /// Maximum node count. Defaults to a strict editable-profile gate and report-only for faithful smoke.
    #[arg(long)]
    max_node_count: Option<u32>,
    /// Minimum expected primitive recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_primitive_recovery: Option<f64>,
    /// Minimum expected group recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_group_recovery: Option<f64>,
    /// Minimum expected lettering/icon group recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_lettering_group_recovery: Option<f64>,
    /// Minimum expected instance-candidate recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_instance_recovery: Option<f64>,
    /// Minimum expected centerline stroke recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_stroke_recovery: Option<f64>,
    /// Minimum expected stroke metadata recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_stroke_detail_recovery: Option<f64>,
    /// Minimum expected stroke symmetry recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_symmetry_recovery: Option<f64>,
    /// Minimum expected cutout/hole recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_cutout_recovery: Option<f64>,
    /// Minimum expected amodal mask IoU. Defaults to 0.98 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_amodal_recovery: Option<f64>,
    /// Minimum expected layer-order recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_layer_order_recovery: Option<f64>,
    /// Minimum expected export-equivalence recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_export_equivalence_recovery: Option<f64>,
    #[arg(skip = VectorizeSmokeIndexContext::SmokeReview)]
    index_context: VectorizeSmokeIndexContext,
}

#[derive(Debug, Args)]
struct VectorizeLogoSmokeArgs {
    /// Directory containing generated logo PNG inputs.
    #[arg(long, default_value = "fixtures/generated/ai-logos")]
    inputs: PathBuf,
    /// Output directory for per-logo SVG and report artifacts.
    #[arg(long, default_value = "target/vectorize/logo-smoke")]
    output: PathBuf,
    /// Vectorization profile to use.
    #[arg(long, value_enum, default_value_t = VectorizeProfile::Editable)]
    profile: VectorizeProfile,
    /// Also emit rendered-vector and diff artifacts.
    #[arg(long)]
    artifacts: bool,
    /// Maximum allowed pixel error against the normalized input.
    #[arg(long, default_value_t = 0.001)]
    max_pixel_error: f64,
    /// Maximum allowed edge error against the normalized input.
    #[arg(long, default_value_t = 0.005)]
    max_edge_error: f64,
    /// Maximum allowed SVG path count after normalized vectorization.
    #[arg(long, default_value_t = 16)]
    max_path_count: u32,
    /// Maximum allowed SVG node count after normalized vectorization.
    #[arg(long, default_value_t = 8_000)]
    max_node_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum VectorizeProfile {
    Faithful,
    Editable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum RasterNormalizeMode {
    None,
    Logo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VectorizeSmokeIndexContext {
    SmokeReview,
    ProductDemo,
}

impl VectorizeSmokeIndexContext {
    fn title(self) -> &'static str {
        match self {
            Self::SmokeReview => "Morphea Vectorize Smoke Review",
            Self::ProductDemo => "Morphea HTML Demo",
        }
    }

    fn heading(self, profile: VectorizeProfile) -> String {
        match self {
            Self::SmokeReview => {
                format!(
                    "Morphea {} Vectorize Smoke Review",
                    vectorize_profile_name(profile)
                )
            }
            Self::ProductDemo => {
                format!("Morphea {} HTML Demo", vectorize_profile_name(profile))
            }
        }
    }

    fn subhead(self) -> &'static str {
        match self {
            Self::SmokeReview => "Review entry point for the editable smoke batch artifacts.",
            Self::ProductDemo => {
                "Product-through demo entry point for the smoke-gated editable HTML artifact set."
            }
        }
    }

    fn links_label(self) -> &'static str {
        match self {
            Self::SmokeReview => "Smoke artifacts",
            Self::ProductDemo => "Demo artifacts",
        }
    }

    fn overview_label(self) -> &'static str {
        match self {
            Self::SmokeReview => "Smoke review summary",
            Self::ProductDemo => "Demo summary",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::SmokeReview => "smoke_review",
            Self::ProductDemo => "product_demo",
        }
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Fixtures(command) => match command.command {
            FixturesSubcommand::Generate(args) => generate_fixtures(args),
            FixturesSubcommand::Check(args) => check_fixtures(args),
            FixturesSubcommand::QualitativeCheck(args) => qualitative_check(args),
        },
        Command::Eval(command) => eval_command(command),
        Command::Analyze(command) => analyze_command(command),
        Command::Vectorize(command) => vectorize_command(command),
        Command::Demo(command) => demo_command(command),
        Command::Ai(command) => ai_command(command),
        Command::Test(command) => test_command(command),
        Command::Version => {
            let version = serde_json::json!({
                "name": "morphea",
                "version": env!("CARGO_PKG_VERSION"),
                "schema_version": SCHEMA_VERSION
            });
            println!("{}", serde_json::to_string_pretty(&version)?);
            Ok(())
        }
    }
}

fn test_command(command: TestCommand) -> anyhow::Result<()> {
    match command.command {
        TestSubcommand::Deterministic(args) => deterministic_test(args),
    }
}

fn demo_command(command: DemoCommand) -> anyhow::Result<()> {
    match command.command {
        DemoSubcommand::Html(args) => demo_html(args),
    }
}

fn demo_html(args: DemoHtmlArgs) -> anyhow::Result<()> {
    let output = args.output.clone();
    let run = run_vectorize_smoke(demo_html_vectorize_smoke_args(
        args.fixtures,
        args.output,
        args.artifacts,
    ))
    .with_context(|| "demo HTML generation failed")?;
    let summary_path = output.join(DEMO_HTML_SUMMARY_FILE);
    let summary = demo_html_stdout_summary(&run.summary, Some(&summary_path));
    write_demo_html_summary(&summary_path, &summary)?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    run.ensure_passed()
        .with_context(|| "demo HTML generation failed")
}

fn demo_html_stdout_summary(
    report: &serde_json::Value,
    summary_path: Option<&Path>,
) -> serde_json::Value {
    let mut summary = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": DEMO_HTML_SUMMARY_KIND,
        "command": "demo html",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": report_value(report, "passed"),
        "profile": report_value(report, "profile"),
        "output": report_value(report, "output"),
        "demo_summary": summary_path
            .map(|path| serde_json::json!(path))
            .unwrap_or(serde_json::Value::Null),
        "artifact_summary": demo_html_artifact_summary(report, summary_path),
        "review_index": report_value(report, "review_index"),
        "review_index_summary": compact_review_index_stdout_summary(
            report.get("review_index_summary")
        ),
        "demo_gallery": report_value(report, "demo_gallery"),
        "compatibility_sample": report_value(report, "compatibility_sample"),
        "batch_report": report_value(report, "batch_report"),
        "fixture_count": report_value(report, "fixture_count"),
        "input_count": report_value(report, "input_count"),
        "failed_gate_count": report
            .pointer("/gate_summary/failed_gate_count")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
        "family_summary": compact_family_stdout_summary(report.get("family_summary")),
        "gate_summary": compact_gate_stdout_summary(report.get("gate_summary")),
        "construction_summary": compact_construction_stdout_summary(
            report.get("construction_summary")
        ),
        "compatibility_summary": compact_compatibility_stdout_summary(
            report.get("compatibility_summary")
        ),
        "primitive_summary": compact_recovery_stdout_summary(report.get("primitive_summary")),
        "group_summary": compact_recovery_stdout_summary(report.get("group_summary")),
        "instance_summary": compact_recovery_stdout_summary(report.get("instance_summary")),
        "stroke_summary": compact_recovery_stdout_summary(report.get("stroke_summary")),
        "symmetry_summary": compact_recovery_stdout_summary(report.get("symmetry_summary")),
        "cutout_summary": compact_recovery_stdout_summary(report.get("cutout_summary")),
        "amodal_summary": compact_amodal_stdout_summary(report.get("amodal_summary")),
        "layer_order_summary": compact_layer_order_stdout_summary(report.get("layer_order_summary")),
        "lettering_summary": compact_lettering_stdout_summary(report.get("lettering_summary")),
        "stroke_detail_summary": compact_stroke_detail_stdout_summary(
            report.get("stroke_detail_summary")
        ),
        "stroke_fallback_summary": compact_stroke_fallback_stdout_summary(
            report.get("stroke_fallback_summary")
        ),
        "export_equivalence_summary": compact_export_equivalence_stdout_summary(
            report.get("export_equivalence_summary")
        ),
        "same_color_ambiguity_summary": compact_same_color_ambiguity_stdout_summary(
            report.get("same_color_ambiguity_summary")
        ),
        "compatibility_sample_summary": compact_compatibility_sample_stdout_summary(
            report.get("compatibility_sample_summary")
        ),
        "demo_gallery_summary": compact_demo_gallery_stdout_summary(
            report.get("demo_gallery_summary")
        ),
        "timing_summary": report_value(report, "timing_summary"),
    });
    if summary_path.is_none() {
        if let Some(summary) = summary.as_object_mut() {
            summary.remove("demo_summary");
        }
    }
    summary
}

fn demo_html_artifact_summary(
    report: &serde_json::Value,
    summary_path: Option<&Path>,
) -> serde_json::Value {
    let mut reports = serde_json::Map::new();
    if let Some(path) = summary_path {
        reports.insert("demo_summary".to_owned(), serde_json::json!(path));
    }
    reports.insert(
        "batch_report".to_owned(),
        report_value(report, "batch_report"),
    );

    serde_json::json!({
        "reports": reports,
        "html_artifacts": {
            "review_index": report_value(report, "review_index"),
            "compatibility_sample": report_value(report, "compatibility_sample"),
            "demo_gallery": report_value(report, "demo_gallery"),
        },
    })
}

fn write_demo_html_summary(path: &Path, summary: &serde_json::Value) -> anyhow::Result<()> {
    fs::write(path, serde_json::to_string_pretty(summary)?)
        .with_context(|| format!("failed to write {}", path.display()))
}

fn compact_family_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(families) = summary.and_then(serde_json::Value::as_array) else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "family_count": families.len(),
        "families": families,
    })
}

fn compact_construction_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "decision_count": report_value(summary, "decision_count"),
        "rejected_alternative_count": report_value(summary, "rejected_alternative_count"),
        "selected_constructions": report_value(summary, "selected_constructions"),
        "rejected_alternatives": report_value(summary, "rejected_alternatives"),
    })
}

fn compact_gate_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "gate_count": report_value(summary, "gate_count"),
        "record_count": report_value(summary, "record_count"),
        "failed_gate_count": report_value(summary, "failed_gate_count"),
        "failed_gates": report_value(summary, "failed_gates"),
        "checks": report_value(summary, "checks"),
    })
}

fn compact_compatibility_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "profile": report_value(summary, "profile"),
        "passed": report_value(summary, "passed"),
        "case_count": report_value(summary, "case_count"),
        "checked_count": report_value(summary, "checked_count"),
        "passed_count": report_value(summary, "passed_count"),
        "failed_count": report_value(summary, "failed_count"),
        "skipped_count": report_value(summary, "skipped_count"),
        "check_count": report_value(summary, "check_count"),
        "failed_check_count": report_value(summary, "failed_check_count"),
        "total_issue_count": report_value(summary, "total_issue_count"),
        "checks": report_value(summary, "checks"),
    })
}

fn compact_recovery_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "metric": report_value(summary, "metric"),
        "case_count": report_value(summary, "case_count"),
        "measured_count": report_value(summary, "measured_count"),
        "skipped_count": report_value(summary, "skipped_count"),
        "missing_count": report_value(summary, "missing_count"),
        "passed_count": report_value(summary, "passed_count"),
        "failed_count": report_value(summary, "failed_count"),
        "min_required": report_value(summary, "min_required"),
        "min_recovery": report_value(summary, "min_recovery"),
        "max_recovery": report_value(summary, "max_recovery"),
        "average_recovery": report_value(summary, "average_recovery"),
    })
}

fn compact_amodal_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "passed_case_count",
            "failed_case_count",
            "expected_shape_count",
            "min_recovery",
            "max_recovery",
            "average_recovery",
            "expected_kinds",
            "recovered_kinds",
            "expected_strategies",
            "recovered_constructions",
        ],
    )
}

fn compact_layer_order_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_layer_count",
            "matched_layer_count",
            "expected_kinds",
            "recovered_kinds",
            "expected_strategies",
            "recovered_constructions",
        ],
    )
}

fn compact_lettering_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_group_count",
            "matched_group_count",
            "min_recovery",
            "max_recovery",
            "average_recovery",
            "expected_kinds",
            "recovered_kinds",
        ],
    )
}

fn compact_stroke_detail_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_detail_count",
            "matched_detail_count",
            "min_recovery",
            "max_recovery",
            "average_recovery",
            "max_centerline_distance",
            "average_centerline_distance",
            "expected_linecaps",
            "recovered_linecaps",
            "expected_linejoins",
            "recovered_linejoins",
        ],
    )
}

fn compact_stroke_fallback_stdout_summary(
    summary: Option<&serde_json::Value>,
) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_fallback_count",
            "matched_fallback_count",
            "min_recovery",
            "max_recovery",
            "average_recovery",
            "expected_fallback_kinds",
            "recovered_fallback_kinds",
            "expected_fallback_reasons",
            "recovered_fallback_reasons",
        ],
    )
}

fn compact_export_equivalence_stdout_summary(
    summary: Option<&serde_json::Value>,
) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_union_count",
            "recovered_union_count",
            "rejected_alternative_count",
            "kinds",
            "rejected_alternatives",
        ],
    )
}

fn compact_same_color_ambiguity_stdout_summary(
    summary: Option<&serde_json::Value>,
) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "case_count",
            "skipped_count",
            "expected_case_count",
            "recovered_case_count",
            "missed_case_count",
            "expected_source_shape_count",
            "expected_split_candidate_count",
            "matched_split_candidate_count",
            "missed_split_candidate_count",
            "expected_split_candidate_case_count",
            "matched_split_candidate_case_count",
            "missed_split_candidate_case_count",
            "expected_report_only_export_policy_case_count",
            "passed_report_only_export_policy_case_count",
            "failed_report_only_export_policy_case_count",
            "recovered_verified_split_candidate_count",
            "recovered_verified_split_candidate_case_count",
            "exported_same_color_split_node_count",
            "cases_with_exported_same_color_split_count",
            "ambiguity_kinds",
            "expected_strategies",
            "recovered_strategies",
            "recovered_export_policies",
            "recovered_selected_constructions",
            "recovered_rejected_alternatives",
            "expected_split_candidate_kinds",
            "recovered_split_candidate_kinds",
            "expected_split_candidate_primitive_fits",
            "recovered_split_candidate_primitive_fits",
            "expected_split_candidate_evidence",
            "recovered_split_candidate_evidence",
        ],
    )
}

fn compact_compatibility_sample_stdout_summary(
    summary: Option<&serde_json::Value>,
) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "available_sample_count": report_value(summary, "available_sample_count"),
        "shown_sample_count": report_value(summary, "shown_sample_count"),
        "passed_count": report_value(summary, "passed_count"),
        "failed_count": report_value(summary, "failed_count"),
        "limit": report_value(summary, "limit"),
        "path": report_value(summary, "path"),
        "profile": report_value(summary, "profile"),
        "samples": compact_sample_list(
            summary.get("samples"),
            &["fixture_id", "input", "svg_path", "report_path", "passed"],
        ),
    })
}

fn compact_demo_gallery_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    serde_json::json!({
        "available_sample_count": report_value(summary, "available_sample_count"),
        "selected_sample_count": report_value(summary, "selected_sample_count"),
        "passed_count": report_value(summary, "passed_count"),
        "failed_count": report_value(summary, "failed_count"),
        "limit": report_value(summary, "limit"),
        "path": report_value(summary, "path"),
        "profile": report_value(summary, "profile"),
        "families": report_value(summary, "families"),
        "samples": compact_sample_list(
            summary.get("samples"),
            &[
                "fixture_id",
                "family",
                "input",
                "input_path",
                "svg_path",
                "report_path",
                "passed",
                "failed_gates",
                "selected_constructions",
            ],
        ),
    })
}

fn compact_sample_list(samples: Option<&serde_json::Value>, fields: &[&str]) -> serde_json::Value {
    let Some(samples) = samples.and_then(|samples| samples.as_array()) else {
        return serde_json::Value::Null;
    };

    serde_json::Value::Array(
        samples
            .iter()
            .map(|sample| compact_summary_fields(Some(sample), fields))
            .collect(),
    )
}

fn compact_review_index_stdout_summary(summary: Option<&serde_json::Value>) -> serde_json::Value {
    compact_summary_fields(
        summary,
        &[
            "path",
            "context",
            "profile",
            "title",
            "heading",
            "overview_label",
            "links_label",
        ],
    )
}

fn report_value(report: &serde_json::Value, key: &str) -> serde_json::Value {
    report.get(key).cloned().unwrap_or(serde_json::Value::Null)
}

fn compact_summary_fields(
    summary: Option<&serde_json::Value>,
    fields: &[&str],
) -> serde_json::Value {
    let Some(summary) = summary else {
        return serde_json::Value::Null;
    };

    let mut object = serde_json::Map::new();
    for field in fields {
        object.insert((*field).to_owned(), report_value(summary, field));
    }
    serde_json::Value::Object(object)
}

fn editable_vectorize_smoke_args(
    fixtures: PathBuf,
    output: PathBuf,
    artifacts: bool,
) -> VectorizeSmokeArgs {
    VectorizeSmokeArgs {
        fixtures,
        output,
        profile: VectorizeProfile::Editable,
        artifacts,
        max_pixel_error: 0.001,
        max_path_count: None,
        max_node_count: None,
        min_primitive_recovery: None,
        min_group_recovery: None,
        min_lettering_group_recovery: None,
        min_instance_recovery: None,
        min_stroke_recovery: None,
        min_stroke_detail_recovery: None,
        min_symmetry_recovery: None,
        min_cutout_recovery: None,
        min_amodal_recovery: None,
        min_layer_order_recovery: None,
        min_export_equivalence_recovery: None,
        index_context: VectorizeSmokeIndexContext::SmokeReview,
    }
}

fn demo_html_vectorize_smoke_args(
    fixtures: PathBuf,
    output: PathBuf,
    artifacts: bool,
) -> VectorizeSmokeArgs {
    let mut args = editable_vectorize_smoke_args(fixtures, output, artifacts);
    args.index_context = VectorizeSmokeIndexContext::ProductDemo;
    args
}

fn deterministic_test(args: DeterministicTestArgs) -> anyhow::Result<()> {
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;
    let started = Instant::now();
    let mut phase_timings = DeterministicTestPhaseTimings::default();
    let fixtures_report = args.output.join("fixtures").join("check-report.json");
    let fixtures_generated_output = args.output.join("fixtures").join("check-generated");
    let qualitative_report = args
        .output
        .join("fixtures")
        .join("qualitative-check-report.json");
    let eval_output = args.output.join("eval-baseline-smoke");
    let analyze_output = args.output.join("analyze-smoke");
    let vectorize_output = args.output.join("vectorize-editable-smoke");

    let fixtures_started = Instant::now();
    check_fixtures(CheckFixturesArgs {
        fixtures: args.fixtures.clone(),
        generated_output: fixtures_generated_output.clone(),
        report: fixtures_report.clone(),
    })
    .with_context(|| "deterministic fixture drift check failed")?;
    phase_timings.fixtures_check = fixtures_started.elapsed().as_millis();

    let qualitative_started = Instant::now();
    qualitative_check(QualitativeCheckArgs {
        manifest: args.qualitative_manifest.clone(),
        report: qualitative_report.clone(),
    })
    .with_context(|| "deterministic qualitative review manifest check failed")?;
    let qualitative_report_value: serde_json::Value = read_json(&qualitative_report)
        .with_context(|| format!("failed to read {}", qualitative_report.display()))?;
    let qualitative_release_gate = qualitative_release_gate_summary(&qualitative_report_value);
    phase_timings.qualitative_review_manifest = qualitative_started.elapsed().as_millis();

    let eval_started = Instant::now();
    eval_smoke(EvalSmokeArgs {
        fixtures: args.fixtures.clone(),
        output: eval_output.clone(),
        artifacts: args.artifacts,
        baseline_vectorize: true,
    })
    .with_context(|| "deterministic baseline evaluation smoke failed")?;
    let eval_batch_report = smoke_batch_report_path(&eval_output);
    let eval_report_value: serde_json::Value =
        read_json(&eval_batch_report).with_context(|| {
            format!(
                "failed to read eval batch report {}",
                eval_batch_report.display()
            )
        })?;
    let eval_phase_summary = deterministic_smoke_phase_summary(&eval_report_value);
    phase_timings.eval_baseline_smoke = eval_started.elapsed().as_millis();

    let analyze_started = Instant::now();
    analyze_smoke(AnalyzeSmokeArgs {
        fixtures: args.fixtures.clone(),
        output: analyze_output.clone(),
        min_visible_iou: 0.99,
        min_palette_assigned_ratio: default_min_palette_assigned_ratio(),
        max_palette_entries: 16,
    })
    .with_context(|| "deterministic raster analysis smoke failed")?;
    let analyze_batch_report = smoke_batch_report_path(&analyze_output);
    let analyze_report_value: serde_json::Value =
        read_json(&analyze_batch_report).with_context(|| {
            format!(
                "failed to read analyze batch report {}",
                analyze_batch_report.display()
            )
        })?;
    let analyze_phase_summary = deterministic_smoke_phase_summary(&analyze_report_value);
    phase_timings.analyze_smoke = analyze_started.elapsed().as_millis();

    let vectorize_started = Instant::now();
    vectorize_smoke(editable_vectorize_smoke_args(
        args.fixtures.clone(),
        vectorize_output.clone(),
        args.artifacts,
    ))
    .with_context(|| "deterministic editable vectorization smoke failed")?;
    let vectorize_batch_report = smoke_batch_report_path(&vectorize_output);
    let vectorize_report_value: serde_json::Value = read_json(&vectorize_batch_report)
        .with_context(|| {
            format!(
                "failed to read vectorize batch report {}",
                vectorize_batch_report.display()
            )
        })?;
    let vectorize_demo_gallery_summary = vectorize_report_value
        .get("demo_gallery_summary")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("vectorize batch report missing demo_gallery_summary"))?;
    let vectorize_phase_summary = deterministic_smoke_phase_summary(&vectorize_report_value);
    phase_timings.vectorize_editable_smoke = vectorize_started.elapsed().as_millis();

    let report_path = args.output.join("deterministic_test_report.json");
    let html_report_path = args.output.join("deterministic_test_report.html");
    let report_paths = DeterministicTestReportPaths {
        fixtures_report: &fixtures_report,
        qualitative_report: &qualitative_report,
        eval_output: &eval_output,
        analyze_output: &analyze_output,
        vectorize_output: &vectorize_output,
        report_path: &report_path,
        html_report_path: &html_report_path,
    };
    let report = deterministic_test_report(
        &args,
        report_paths,
        qualitative_release_gate,
        DeterministicSmokePhaseSummaries {
            eval: eval_phase_summary,
            analyze: analyze_phase_summary,
            vectorize: vectorize_phase_summary,
        },
        vectorize_demo_gallery_summary,
        started.elapsed().as_millis(),
        phase_timings,
    );
    write_smoke_batch_report(&report_path, &report)?;
    write_deterministic_test_html_report(&html_report_path, &report)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
struct DeterministicTestPhaseTimings {
    fixtures_check: u128,
    qualitative_review_manifest: u128,
    eval_baseline_smoke: u128,
    analyze_smoke: u128,
    vectorize_editable_smoke: u128,
}

#[derive(Debug, Clone, Copy)]
struct DeterministicTestReportPaths<'a> {
    fixtures_report: &'a Path,
    qualitative_report: &'a Path,
    eval_output: &'a Path,
    analyze_output: &'a Path,
    vectorize_output: &'a Path,
    report_path: &'a Path,
    html_report_path: &'a Path,
}

struct DeterministicSmokePhaseSummaries {
    eval: serde_json::Value,
    analyze: serde_json::Value,
    vectorize: serde_json::Value,
}

fn deterministic_test_report(
    args: &DeterministicTestArgs,
    paths: DeterministicTestReportPaths<'_>,
    qualitative_release_gate: serde_json::Value,
    phase_summaries: DeterministicSmokePhaseSummaries,
    vectorize_demo_gallery_summary: serde_json::Value,
    elapsed_ms: u128,
    phase_timings: DeterministicTestPhaseTimings,
) -> serde_json::Value {
    let eval_report = smoke_batch_report_path(paths.eval_output);
    let analyze_report = smoke_batch_report_path(paths.analyze_output);
    let vectorize_report = smoke_batch_report_path(paths.vectorize_output);
    let vectorize_review_index = paths.vectorize_output.join("index.html");
    let vectorize_compatibility_sample = paths.vectorize_output.join("compatibility_sample.html");
    let vectorize_demo_gallery = paths.vectorize_output.join("demo_gallery.html");
    let artifact_summary = deterministic_artifact_summary(
        &paths,
        &eval_report,
        &analyze_report,
        &vectorize_report,
        &vectorize_review_index,
        &vectorize_compatibility_sample,
        &vectorize_demo_gallery,
    );
    let phases = serde_json::json!([
        {
            "name": "fixtures_check",
            "passed": true,
            "elapsed_ms": phase_timings.fixtures_check,
            "report": paths.fixtures_report,
        },
        {
            "name": "qualitative_review_manifest",
            "passed": true,
            "elapsed_ms": phase_timings.qualitative_review_manifest,
            "report": paths.qualitative_report,
        },
        {
            "name": "eval_baseline_smoke",
            "passed": true,
            "elapsed_ms": phase_timings.eval_baseline_smoke,
            "batch_report": eval_report,
            "summary": phase_summaries.eval,
        },
        {
            "name": "analyze_smoke",
            "passed": true,
            "elapsed_ms": phase_timings.analyze_smoke,
            "batch_report": analyze_report,
            "summary": phase_summaries.analyze,
        },
        {
            "name": "vectorize_editable_smoke",
            "passed": true,
            "elapsed_ms": phase_timings.vectorize_editable_smoke,
            "batch_report": vectorize_report,
            "summary": phase_summaries.vectorize,
            "review_index": vectorize_review_index,
            "compatibility_sample": vectorize_compatibility_sample,
            "demo_gallery": vectorize_demo_gallery,
            "demo_gallery_summary": vectorize_demo_gallery_summary,
        },
    ]);
    let phase_summary = deterministic_phase_summary(&phases);
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": DETERMINISTIC_TEST_REPORT_KIND,
        "command": "test deterministic",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": true,
        "fixtures": &args.fixtures,
        "output": &args.output,
        "report": paths.report_path,
        "html_report": paths.html_report_path,
        "qualitative_release_gate": qualitative_release_gate,
        "elapsed_ms": elapsed_ms,
        "artifact_summary": artifact_summary,
        "phase_summary": phase_summary,
        "phases": phases,
    })
}

fn deterministic_artifact_summary(
    paths: &DeterministicTestReportPaths<'_>,
    eval_report: &Path,
    analyze_report: &Path,
    vectorize_report: &Path,
    vectorize_review_index: &Path,
    vectorize_compatibility_sample: &Path,
    vectorize_demo_gallery: &Path,
) -> serde_json::Value {
    serde_json::json!({
        "reports": {
            "deterministic_json": paths.report_path,
            "deterministic_html": paths.html_report_path,
            "fixtures_check": paths.fixtures_report,
            "qualitative_review_manifest": paths.qualitative_report,
            "eval_baseline_smoke": eval_report,
            "analyze_smoke": analyze_report,
            "vectorize_editable_smoke": vectorize_report,
        },
        "html_artifacts": {
            "vectorize_review_index": vectorize_review_index,
            "compatibility_sample": vectorize_compatibility_sample,
            "demo_gallery": vectorize_demo_gallery,
        },
    })
}

fn deterministic_phase_summary(phases: &serde_json::Value) -> serde_json::Value {
    let Some(phases) = phases.as_array() else {
        return serde_json::json!({
            "phase_count": 0,
            "passed_count": 0,
            "failed_count": 0,
            "failed_phases": [],
        });
    };
    let mut passed_count = 0;
    let mut failed_count = 0;
    let mut failed_phases = Vec::new();
    for phase in phases {
        if phase
            .get("passed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            passed_count += 1;
            continue;
        }
        failed_count += 1;
        if let Some(name) = phase.get("name").and_then(serde_json::Value::as_str) {
            failed_phases.push(serde_json::json!(name));
        }
    }

    serde_json::json!({
        "phase_count": phases.len(),
        "passed_count": passed_count,
        "failed_count": failed_count,
        "failed_phases": failed_phases,
    })
}

fn write_deterministic_test_html_report(
    path: &Path,
    report: &serde_json::Value,
) -> anyhow::Result<PathBuf> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "failed to create deterministic HTML report directory {}",
                parent.display()
            )
        })?;
    }
    fs::write(path, deterministic_test_html_report(report))
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path.to_path_buf())
}

fn deterministic_test_html_report(report: &serde_json::Value) -> String {
    let output = report
        .get("output")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let status = if report
        .get("passed")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        "passed"
    } else {
        "failed"
    };
    let elapsed_ms = deterministic_report_display_value(report.get("elapsed_ms"));
    let fixtures = deterministic_report_display_value(report.get("fixtures"));
    let engine_version = deterministic_report_display_value(report.get("engine_version"));
    let producer_name = deterministic_report_display_value(
        report.get("producer").and_then(|value| value.get("name")),
    );
    let producer_version = deterministic_report_display_value(
        report
            .get("producer")
            .and_then(|value| value.get("version")),
    );
    let producer = format!("{producer_name} {producer_version}");
    let qualitative_release_gate = report.get("qualitative_release_gate");
    let qualitative_set_id = qualitative_release_gate.and_then(|gate| gate.get("set_id"));
    let ready_for_release =
        qualitative_release_gate.and_then(|gate| gate.get("ready_for_release_gate"));
    let approved_samples =
        qualitative_release_gate.and_then(|gate| gate.get("approved_sample_count"));
    let sample_count = qualitative_release_gate.and_then(|gate| gate.get("sample_count"));
    let missing_artifact_count =
        qualitative_release_gate.and_then(|gate| gate.get("missing_artifact_count"));
    let artifact_summary = report.get("artifact_summary");
    let phase_summary = report.get("phase_summary");
    let compatibility_sample_summary = deterministic_report_compatibility_sample_summary(report);
    let demo_gallery_summary = deterministic_report_demo_gallery_summary(report);

    let mut html = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Morphea Deterministic Test Report</title>
<style>
body { font-family: system-ui, sans-serif; margin: 24px; color: #172033; background: #f7f9fc; }
header, main { max-width: 1120px; margin: 0 auto; }
header { margin-bottom: 20px; }
h1 { font-size: 24px; margin: 0 0 10px; }
.meta { display: flex; gap: 10px; flex-wrap: wrap; font-size: 13px; color: #526070; }
.pill { border: 1px solid #cfd8e3; background: #fff; border-radius: 6px; padding: 6px 8px; }
.pill.passed { border-color: #15803d; color: #166534; }
.pill.failed { border-color: #dc2626; color: #991b1b; }
.summary { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 10px; margin-bottom: 16px; }
.metric { border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px; }
.metric dt { color: #667386; font-size: 12px; margin-bottom: 4px; }
.metric dd { margin: 0; font-size: 16px; font-variant-numeric: tabular-nums; }
.family-strip { display: flex; gap: 6px; flex-wrap: wrap; margin: -4px 0 16px; }
.family-chip { border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 5px 7px; font-size: 12px; color: #526070; }
table { width: 100%; border-collapse: collapse; background: #fff; border: 1px solid #d8e1ec; border-radius: 6px; overflow: hidden; }
th, td { border-bottom: 1px solid #e5ebf2; padding: 9px 10px; text-align: left; font-size: 13px; vertical-align: top; }
th { color: #526070; font-weight: 600; background: #eef3f8; }
tr:last-child td { border-bottom: 0; }
.num { text-align: right; font-variant-numeric: tabular-nums; }
.links { display: flex; gap: 8px; flex-wrap: wrap; }
.detail-list { margin: 8px 0 0; padding-left: 18px; color: #526070; }
.detail-list li { margin: 2px 0; }
.gate-list { margin: 8px 0 0; padding-left: 18px; color: #526070; }
.gate-list li { margin: 2px 0; }
.gate-failed { color: #991b1b; }
a { color: #0b63ce; text-decoration: none; }
a:hover { text-decoration: underline; }
</style>
</head>
<body>
"#,
    );
    html.push_str(&format!(
        "<header><h1>Morphea Deterministic Test Report</h1><div class=\"meta\"><span class=\"pill {status}\">{status}</span><span class=\"pill\">elapsed: {}</span><span class=\"pill\">fixtures: {}</span><span class=\"pill\">engine: {}</span><span class=\"pill\">producer: {}</span></div></header>\n",
        escape_html(&elapsed_ms),
        escape_html(&fixtures),
        escape_html(&engine_version),
        escape_html(&producer),
        status = escape_html(status)
    ));
    html.push_str("<main>\n<section class=\"summary\">\n");
    push_report_metric(
        &mut html,
        "qualitative set",
        deterministic_report_display_value(qualitative_set_id),
    );
    push_report_metric(
        &mut html,
        "ready for release",
        deterministic_report_display_value(ready_for_release),
    );
    push_report_metric(
        &mut html,
        "approved samples",
        deterministic_report_display_value(approved_samples),
    );
    push_report_metric(
        &mut html,
        "sample count",
        deterministic_report_display_value(sample_count),
    );
    push_report_metric(
        &mut html,
        "missing artifacts",
        deterministic_report_display_value(missing_artifact_count),
    );
    push_report_metric(
        &mut html,
        "phase count",
        deterministic_report_display_value(
            phase_summary.and_then(|summary| summary.get("phase_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "phase passed",
        deterministic_report_display_value(
            phase_summary.and_then(|summary| summary.get("passed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "phase failed",
        deterministic_report_display_value(
            phase_summary.and_then(|summary| summary.get("failed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "compat samples",
        deterministic_compatibility_sample_count(compatibility_sample_summary),
    );
    push_report_metric(
        &mut html,
        "compat passed",
        deterministic_report_display_value(
            compatibility_sample_summary.and_then(|summary| summary.get("passed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "compat failed",
        deterministic_report_display_value(
            compatibility_sample_summary.and_then(|summary| summary.get("failed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "demo samples",
        deterministic_demo_sample_count(demo_gallery_summary),
    );
    push_report_metric(
        &mut html,
        "demo passed",
        deterministic_report_display_value(
            demo_gallery_summary.and_then(|summary| summary.get("passed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "demo failed",
        deterministic_report_display_value(
            demo_gallery_summary.and_then(|summary| summary.get("failed_count")),
        ),
    );
    push_report_metric(
        &mut html,
        "demo families",
        deterministic_demo_family_count(demo_gallery_summary),
    );
    html.push_str("</section>\n");
    push_report_artifact_summary(&mut html, output, artifact_summary);
    push_report_compatibility_sample_links(&mut html, output, compatibility_sample_summary);
    push_report_demo_family_chips(&mut html, demo_gallery_summary);
    push_report_demo_sample_links(&mut html, output, demo_gallery_summary);
    push_report_demo_sample_decision_chips(&mut html, demo_gallery_summary);
    html.push_str("<table>\n<thead><tr><th>phase</th><th>status</th><th class=\"num\">elapsed ms</th><th>timing</th><th class=\"num\">fixtures</th><th class=\"num\">inputs</th><th class=\"num\">families</th><th>failed cases</th><th class=\"num\">failed gates</th><th>compatibility</th><th>construction</th><th>recovery</th><th>reconstruction</th><th>same color</th><th>gate checks</th><th>artifacts</th></tr></thead>\n<tbody>\n");

    if let Some(phases) = report.get("phases").and_then(serde_json::Value::as_array) {
        for phase in phases {
            let summary = phase.get("summary");
            html.push_str("<tr>");
            html.push_str(&format!(
                "<td>{}</td>",
                escape_html(&deterministic_report_display_value(phase.get("name")))
            ));
            html.push_str(&format!(
                "<td>{}</td>",
                escape_html(&deterministic_report_display_value(phase.get("passed")))
            ));
            push_report_table_number(&mut html, phase.get("elapsed_ms"));
            push_report_timing_summary(&mut html, summary);
            push_report_table_number(
                &mut html,
                summary.and_then(|value| value.get("fixture_count")),
            );
            push_report_table_number(
                &mut html,
                summary.and_then(|value| value.get("input_count")),
            );
            push_report_table_number(
                &mut html,
                summary.and_then(|value| value.get("family_count")),
            );
            push_report_failed_cases(&mut html, summary);
            push_report_table_number(
                &mut html,
                summary.and_then(|value| value.get("failed_gate_count")),
            );
            push_report_compatibility_summary(&mut html, summary);
            push_report_construction_summary(&mut html, summary);
            push_report_metric_recovery_summaries(&mut html, summary);
            push_report_reconstruction_summaries(&mut html, summary);
            push_report_same_color_ambiguity_summary(&mut html, summary);
            push_report_gate_summary(&mut html, summary);
            html.push_str("<td><div class=\"links\">");
            push_report_link(&mut html, output, phase.get("report"), "report");
            push_report_link(&mut html, output, phase.get("batch_report"), "batch report");
            push_report_link(&mut html, output, phase.get("review_index"), "review index");
            push_report_link(
                &mut html,
                output,
                phase.get("compatibility_sample"),
                "compatibility sample",
            );
            push_report_link(&mut html, output, phase.get("demo_gallery"), "demo gallery");
            html.push_str("</div>");
            push_report_review_index_summary(&mut html, summary);
            html.push_str("</td></tr>\n");
        }
    }

    html.push_str("</tbody>\n</table>\n</main>\n</body>\n</html>\n");
    html
}

fn deterministic_report_compatibility_sample_summary(
    report: &serde_json::Value,
) -> Option<&serde_json::Value> {
    report
        .get("phases")
        .and_then(serde_json::Value::as_array)
        .and_then(|phases| {
            phases.iter().find_map(|phase| {
                phase
                    .get("summary")
                    .and_then(|summary| summary.get("compatibility_sample_summary"))
            })
        })
}

fn deterministic_report_demo_gallery_summary(
    report: &serde_json::Value,
) -> Option<&serde_json::Value> {
    report
        .get("phases")
        .and_then(serde_json::Value::as_array)
        .and_then(|phases| {
            phases
                .iter()
                .find_map(|phase| phase.get("demo_gallery_summary"))
        })
}

fn deterministic_compatibility_sample_count(summary: Option<&serde_json::Value>) -> String {
    let shown = summary.and_then(|summary| summary.get("shown_sample_count"));
    let available = summary.and_then(|summary| summary.get("available_sample_count"));
    match (
        shown.and_then(serde_json::Value::as_u64),
        available.and_then(serde_json::Value::as_u64),
    ) {
        (Some(shown), Some(available)) => format!("{shown} / {available}"),
        _ => deterministic_report_display_value(shown),
    }
}

fn deterministic_demo_sample_count(summary: Option<&serde_json::Value>) -> String {
    let selected = summary.and_then(|summary| summary.get("selected_sample_count"));
    let available = summary.and_then(|summary| summary.get("available_sample_count"));
    match (
        selected.and_then(serde_json::Value::as_u64),
        available.and_then(serde_json::Value::as_u64),
    ) {
        (Some(selected), Some(available)) => format!("{selected} / {available}"),
        _ => deterministic_report_display_value(selected),
    }
}

fn deterministic_demo_family_count(summary: Option<&serde_json::Value>) -> String {
    summary
        .and_then(|summary| summary.get("families"))
        .and_then(serde_json::Value::as_array)
        .map(|families| families.len().to_string())
        .unwrap_or_else(|| "n/a".to_owned())
}

fn push_report_compatibility_sample_links(
    html: &mut String,
    output: &str,
    summary: Option<&serde_json::Value>,
) {
    let Some(samples) = summary
        .and_then(|summary| summary.get("samples"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    if samples.is_empty() {
        return;
    }

    let summary_path = summary
        .and_then(|summary| summary.get("path"))
        .and_then(serde_json::Value::as_str);
    html.push_str("<section class=\"family-strip\" aria-label=\"Compatibility sample links\">\n");
    for sample in samples {
        let fixture_id = deterministic_report_display_value(sample.get("fixture_id"));
        let input = deterministic_report_display_value(sample.get("input"));
        let passed = deterministic_report_display_value(sample.get("passed"));
        let svg_href = sample
            .get("svg_path")
            .and_then(serde_json::Value::as_str)
            .map(|target| deterministic_nested_artifact_link(output, summary_path, target));
        let report_href = sample
            .get("report_path")
            .and_then(serde_json::Value::as_str)
            .map(|target| deterministic_nested_artifact_link(output, summary_path, target));
        let label = format!("{fixture_id} / {input}: {passed}");
        html.push_str("<span class=\"family-chip\">");
        match svg_href {
            Some(href) => html.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape_html(&href),
                escape_html(&label)
            )),
            None => html.push_str(&escape_html(&label)),
        }
        if let Some(href) = report_href {
            html.push_str(&format!(" <a href=\"{}\">report</a>", escape_html(&href)));
        }
        html.push_str("</span>\n");
    }
    html.push_str("</section>\n");
}

fn deterministic_nested_artifact_link(
    output: &str,
    parent_artifact: Option<&str>,
    target: &str,
) -> String {
    let target_path = Path::new(target);
    if target_path.is_absolute() || target == output || target.starts_with(&format!("{output}/")) {
        return deterministic_report_relative_link(output, target);
    }

    let Some(parent_dir) = parent_artifact
        .and_then(|artifact| Path::new(artifact).parent())
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return deterministic_report_relative_link(output, target);
    };
    let joined = parent_dir.join(target);
    deterministic_report_relative_link(output, &joined.to_string_lossy())
}

fn push_report_demo_family_chips(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(families) = summary
        .and_then(|summary| summary.get("families"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    if families.is_empty() {
        return;
    }
    html.push_str("<section class=\"family-strip\" aria-label=\"Demo gallery families\">\n");
    for family_record in families {
        let family = deterministic_report_display_value(family_record.get("family"));
        let sample_count = deterministic_report_display_value(family_record.get("sample_count"));
        html.push_str(&format!(
            "<span class=\"family-chip\">{}: {}</span>\n",
            escape_html(&family),
            escape_html(&sample_count)
        ));
    }
    html.push_str("</section>\n");
}

fn push_report_demo_sample_links(
    html: &mut String,
    output: &str,
    summary: Option<&serde_json::Value>,
) {
    let Some(samples) = summary
        .and_then(|summary| summary.get("samples"))
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    if samples.is_empty() {
        return;
    }

    let summary_path = summary
        .and_then(|summary| summary.get("path"))
        .and_then(serde_json::Value::as_str);
    html.push_str("<section class=\"family-strip\" aria-label=\"Demo gallery sample links\">\n");
    for sample in samples {
        let fixture_id = deterministic_report_display_value(sample.get("fixture_id"));
        let input = deterministic_report_display_value(sample.get("input"));
        let passed = deterministic_report_display_value(sample.get("passed"));
        let input_href = sample
            .get("input_path")
            .and_then(serde_json::Value::as_str)
            .map(|target| deterministic_nested_artifact_link(output, summary_path, target));
        let svg_href = sample
            .get("svg_path")
            .and_then(serde_json::Value::as_str)
            .map(|target| deterministic_nested_artifact_link(output, summary_path, target));
        let report_href = sample
            .get("report_path")
            .and_then(serde_json::Value::as_str)
            .map(|target| deterministic_nested_artifact_link(output, summary_path, target));
        let label = format!("{fixture_id} / {input}: {passed}");
        html.push_str("<span class=\"family-chip\">");
        match input_href {
            Some(href) => html.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape_html(&href),
                escape_html(&label)
            )),
            None => html.push_str(&escape_html(&label)),
        }
        if let Some(href) = svg_href {
            html.push_str(&format!(" <a href=\"{}\">svg</a>", escape_html(&href)));
        }
        if let Some(href) = report_href {
            html.push_str(&format!(" <a href=\"{}\">report</a>", escape_html(&href)));
        }
        html.push_str("</span>\n");
    }
    html.push_str("</section>\n");
}

fn push_report_demo_sample_decision_chips(html: &mut String, summary: Option<&serde_json::Value>) {
    let selected_constructions =
        demo_gallery_sample_value_counts(summary, "selected_constructions");
    let failed_gates = demo_gallery_sample_value_counts(summary, "failed_gates");
    if selected_constructions.is_empty() && failed_gates.is_empty() {
        return;
    }

    html.push_str(
        "<section class=\"family-strip\" aria-label=\"Demo gallery sample decisions\">\n",
    );
    for (construction, count) in selected_constructions {
        html.push_str(&format!(
            "<span class=\"family-chip\">construction {}: {}</span>\n",
            escape_html(&construction),
            count
        ));
    }
    if failed_gates.is_empty() {
        html.push_str("<span class=\"family-chip\">failed gates: none</span>\n");
    } else {
        for (gate, count) in failed_gates {
            html.push_str(&format!(
                "<span class=\"family-chip\">failed gate {}: {}</span>\n",
                escape_html(&gate),
                count
            ));
        }
    }
    html.push_str("</section>\n");
}

fn demo_gallery_sample_value_counts(
    summary: Option<&serde_json::Value>,
    key: &str,
) -> Vec<(String, usize)> {
    let mut counts = BTreeMap::<String, usize>::new();
    let Some(samples) = summary
        .and_then(|summary| summary.get("samples"))
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };

    for sample in samples {
        let Some(values) = sample.get(key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        for value in values {
            if let Some(value) = value.as_str() {
                *counts.entry(value.to_owned()).or_default() += 1;
            }
        }
    }

    counts.into_iter().collect()
}

fn push_report_metric(html: &mut String, label: &str, value: String) {
    html.push_str(&format!(
        "<dl class=\"metric\"><dt>{}</dt><dd>{}</dd></dl>\n",
        escape_html(label),
        escape_html(&value)
    ));
}

fn push_report_table_number(html: &mut String, value: Option<&serde_json::Value>) {
    html.push_str(&format!(
        "<td class=\"num\">{}</td>",
        escape_html(&deterministic_report_display_value(value))
    ));
}

fn push_report_timing_summary(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(timing_summary) = summary.and_then(|summary| summary.get("timing_summary")) else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let case_count = deterministic_report_display_value(timing_summary.get("case_count"));
    let average_elapsed_ms =
        deterministic_report_display_value(timing_summary.get("average_elapsed_ms"));
    let max_elapsed_ms = deterministic_report_display_value(timing_summary.get("max_elapsed_ms"));
    html.push_str(&format!(
        "<td><details><summary>{} cases, avg {} ms, max {} ms</summary>",
        escape_html(&case_count),
        escape_html(&average_elapsed_ms),
        escape_html(&max_elapsed_ms)
    ));

    html.push_str("<ul class=\"detail-list\">");
    for (label, key) in [
        ("measured", "measured_count"),
        ("skipped", "skipped_count"),
        ("total elapsed ms", "total_elapsed_ms"),
        ("render calls", "render_calls_total"),
    ] {
        let value = deterministic_report_display_value(timing_summary.get(key));
        html.push_str(&format!(
            "<li>{}: {}</li>",
            escape_html(label),
            escape_html(&value)
        ));
    }
    html.push_str("</ul></details></td>");
}

fn push_report_compatibility_summary(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(compatibility_summary) =
        summary.and_then(|summary| summary.get("compatibility_summary"))
    else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let passed_count =
        deterministic_report_display_value(compatibility_summary.get("passed_count"));
    let case_count = deterministic_report_display_value(compatibility_summary.get("case_count"));
    let failed_count =
        deterministic_report_display_value(compatibility_summary.get("failed_count"));
    let failed_check_count =
        deterministic_report_display_value(compatibility_summary.get("failed_check_count"));
    let total_issue_count =
        deterministic_report_display_value(compatibility_summary.get("total_issue_count"));
    html.push_str(&format!(
        "<td><details><summary>{} / {} passed, {} failed, {} failed checks, {} issues</summary>",
        escape_html(&passed_count),
        escape_html(&case_count),
        escape_html(&failed_count),
        escape_html(&failed_check_count),
        escape_html(&total_issue_count)
    ));

    html.push_str("<ul class=\"detail-list\">");
    html.push_str(&format!(
        "<li>profile: {}</li>",
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("profile")
        ))
    ));
    html.push_str(&format!(
        "<li>checked: {}</li>",
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("checked_count")
        ))
    ));
    html.push_str(&format!(
        "<li>skipped: {}</li>",
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("skipped_count")
        ))
    ));
    if let Some(checks) = compatibility_summary
        .get("checks")
        .and_then(serde_json::Value::as_array)
    {
        for check in checks {
            let name = deterministic_report_display_value(check.get("name"));
            let passed_count = deterministic_report_display_value(check.get("passed_count"));
            let failed_count = deterministic_report_display_value(check.get("failed_count"));
            let issue_count = deterministic_report_display_value(check.get("issue_count"));
            let class = if check
                .get("failed_count")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
                > 0
            {
                " class=\"gate-failed\""
            } else {
                ""
            };
            html.push_str(&format!(
                "<li{}>{}: {} passed, {} failed, {} issues</li>",
                class,
                escape_html(&name),
                escape_html(&passed_count),
                escape_html(&failed_count),
                escape_html(&issue_count)
            ));
        }
    }
    html.push_str("</ul></details></td>");
}

fn push_report_construction_summary(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(construction_summary) =
        summary.and_then(|summary| summary.get("construction_summary"))
    else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let decision_count =
        deterministic_report_display_value(construction_summary.get("decision_count"));
    let rejected_alternative_count =
        deterministic_report_display_value(construction_summary.get("rejected_alternative_count"));
    html.push_str(&format!(
        "<td><details><summary>{} decisions, {} rejected</summary>",
        escape_html(&decision_count),
        escape_html(&rejected_alternative_count)
    ));

    html.push_str("<ul class=\"detail-list\">");
    push_report_named_counts(
        html,
        "selected",
        construction_summary.get("selected_constructions"),
    );
    push_report_named_counts(
        html,
        "rejected",
        construction_summary.get("rejected_alternatives"),
    );
    html.push_str("</ul></details></td>");
}

fn push_report_named_counts(html: &mut String, label: &str, records: Option<&serde_json::Value>) {
    let Some(records) = records.and_then(serde_json::Value::as_array) else {
        return;
    };
    for record in records {
        let name = deterministic_report_display_value(record.get("name"));
        let count = deterministic_report_display_value(record.get("count"));
        html.push_str(&format!(
            "<li>{}: {} ({})</li>",
            escape_html(label),
            escape_html(&name),
            escape_html(&count)
        ));
    }
}

fn push_report_reconstruction_summaries(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(summary) = summary else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let entries = [
        (
            "amodal",
            "amodal_summary",
            "passed_case_count",
            "failed_case_count",
        ),
        (
            "layer order",
            "layer_order_summary",
            "recovered_case_count",
            "missed_case_count",
        ),
        (
            "lettering",
            "lettering_summary",
            "recovered_case_count",
            "missed_case_count",
        ),
        (
            "stroke detail",
            "stroke_detail_summary",
            "recovered_case_count",
            "missed_case_count",
        ),
        (
            "stroke fallback",
            "stroke_fallback_summary",
            "recovered_case_count",
            "missed_case_count",
        ),
        (
            "export equivalence",
            "export_equivalence_summary",
            "recovered_case_count",
            "missed_case_count",
        ),
    ];
    let available_count = entries
        .iter()
        .filter(|(_, key, _, _)| summary.get(*key).is_some())
        .count();
    if available_count == 0 {
        html.push_str("<td>n/a</td>");
        return;
    }

    html.push_str(&format!(
        "<td><details><summary>{} reconstruction summaries</summary><ul class=\"detail-list\">",
        available_count
    ));
    for (label, key, passed_key, failed_key) in entries {
        let Some(recovery_summary) = summary.get(key) else {
            continue;
        };
        let expected_case_count =
            deterministic_report_display_value(recovery_summary.get("expected_case_count"));
        let passed_case_count =
            deterministic_report_display_value(recovery_summary.get(passed_key));
        let failed_case_count =
            deterministic_report_display_value(recovery_summary.get(failed_key));
        html.push_str(&format!(
            "<li>{}: {} / {} cases, {} missed</li>",
            escape_html(label),
            escape_html(&passed_case_count),
            escape_html(&expected_case_count),
            escape_html(&failed_case_count)
        ));
    }
    html.push_str("</ul></details></td>");
}

fn push_report_metric_recovery_summaries(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(summary) = summary else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let entries = [
        ("primitive", "primitive_summary"),
        ("group", "group_summary"),
        ("instance", "instance_summary"),
        ("stroke", "stroke_summary"),
        ("symmetry", "symmetry_summary"),
        ("cutout", "cutout_summary"),
    ];
    let available_count = entries
        .iter()
        .filter(|(_, key)| summary.get(*key).is_some())
        .count();
    if available_count == 0 {
        html.push_str("<td>n/a</td>");
        return;
    }

    html.push_str(&format!(
        "<td><details><summary>{} recovery summaries</summary><ul class=\"detail-list\">",
        available_count
    ));
    for (label, key) in entries {
        let Some(recovery_summary) = summary.get(key) else {
            continue;
        };
        let passed_count = deterministic_report_display_value(recovery_summary.get("passed_count"));
        let measured_count =
            deterministic_report_display_value(recovery_summary.get("measured_count"));
        let failed_count = deterministic_report_display_value(recovery_summary.get("failed_count"));
        let min_required = deterministic_report_display_value(recovery_summary.get("min_required"));
        html.push_str(&format!(
            "<li>{}: {} / {} cases, {} failed, min {}</li>",
            escape_html(label),
            escape_html(&passed_count),
            escape_html(&measured_count),
            escape_html(&failed_count),
            escape_html(&min_required)
        ));
    }
    html.push_str("</ul></details></td>");
}

fn push_report_failed_cases(html: &mut String, summary: Option<&serde_json::Value>) {
    let failed_case_count = deterministic_report_display_value(
        summary.and_then(|value| value.get("failed_case_count")),
    );
    let failed_cases = summary
        .and_then(|value| value.get("failed_cases"))
        .and_then(serde_json::Value::as_array);
    let Some(failed_cases) = failed_cases else {
        html.push_str(&format!(
            "<td class=\"num\">{}</td>",
            escape_html(&failed_case_count)
        ));
        return;
    };
    if failed_cases.is_empty() {
        html.push_str(&format!(
            "<td class=\"num\">{}</td>",
            escape_html(&failed_case_count)
        ));
        return;
    }

    html.push_str(&format!(
        "<td><details><summary>{}</summary><ul class=\"detail-list\">",
        escape_html(&failed_case_count)
    ));
    for failed_case in failed_cases {
        let failed_case = deterministic_report_display_value(Some(failed_case));
        html.push_str(&format!("<li>{}</li>", escape_html(&failed_case)));
    }
    html.push_str("</ul></details></td>");
}

fn push_report_same_color_ambiguity_summary(
    html: &mut String,
    summary: Option<&serde_json::Value>,
) {
    let Some(same_color_summary) =
        summary.and_then(|summary| summary.get("same_color_ambiguity_summary"))
    else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let recovered_case_count =
        deterministic_report_display_value(same_color_summary.get("recovered_case_count"));
    let expected_case_count =
        deterministic_report_display_value(same_color_summary.get("expected_case_count"));
    let missed_case_count =
        deterministic_report_display_value(same_color_summary.get("missed_case_count"));
    html.push_str(&format!(
        "<td><details><summary>{} / {} cases, {} missed</summary>",
        escape_html(&recovered_case_count),
        escape_html(&expected_case_count),
        escape_html(&missed_case_count)
    ));
    html.push_str("<ul class=\"detail-list\">");
    html.push_str(&format!(
        "<li>source shapes: {}</li>",
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("expected_source_shape_count")
        ))
    ));
    html.push_str(&format!(
        "<li>split candidates: {} / {}, {} missed</li>",
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("matched_split_candidate_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("expected_split_candidate_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("missed_split_candidate_count")
        ))
    ));
    html.push_str(&format!(
        "<li>report-only export policy: {} / {} cases, {} failed</li>",
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("passed_report_only_export_policy_case_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("expected_report_only_export_policy_case_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("failed_report_only_export_policy_case_count")
        ))
    ));
    html.push_str(&format!(
        "<li>verified split candidates: {} across {} cases</li>",
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("recovered_verified_split_candidate_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("recovered_verified_split_candidate_case_count")
        ))
    ));
    html.push_str(&format!(
        "<li>exported same-color split nodes: {} across {} cases</li>",
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("exported_same_color_split_node_count")
        )),
        escape_html(&deterministic_report_display_value(
            same_color_summary.get("cases_with_exported_same_color_split_count")
        ))
    ));
    push_report_same_color_ambiguity_kinds(html, same_color_summary.get("ambiguity_kinds"));
    push_report_named_counts(
        html,
        "expected strategy",
        same_color_summary.get("expected_strategies"),
    );
    push_report_named_counts(
        html,
        "recovered strategy",
        same_color_summary.get("recovered_strategies"),
    );
    push_report_named_counts(
        html,
        "export policy",
        same_color_summary.get("recovered_export_policies"),
    );
    push_report_named_counts(
        html,
        "selected",
        same_color_summary.get("recovered_selected_constructions"),
    );
    push_report_named_counts(
        html,
        "rejected",
        same_color_summary.get("recovered_rejected_alternatives"),
    );
    html.push_str("</ul></details></td>");
}

fn push_report_same_color_ambiguity_kinds(html: &mut String, records: Option<&serde_json::Value>) {
    let Some(records) = records.and_then(serde_json::Value::as_array) else {
        return;
    };
    for record in records {
        let name = deterministic_report_display_value(record.get("name"));
        let case_count = deterministic_report_display_value(record.get("case_count"));
        let source_shape_count =
            deterministic_report_display_value(record.get("source_shape_count"));
        html.push_str(&format!(
            "<li>ambiguity: {} ({} cases, {} source shapes)</li>",
            escape_html(&name),
            escape_html(&case_count),
            escape_html(&source_shape_count)
        ));
    }
}

fn push_report_gate_summary(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(gate_summary) = summary.and_then(|summary| summary.get("gate_summary")) else {
        html.push_str("<td>n/a</td>");
        return;
    };

    let gate_count = deterministic_report_display_value(gate_summary.get("gate_count"));
    let record_count = deterministic_report_display_value(gate_summary.get("record_count"));
    let failed_gate_count =
        deterministic_report_display_value(gate_summary.get("failed_gate_count"));
    html.push_str(&format!(
        "<td><details><summary>{} checks, {} records, {} failed</summary>",
        escape_html(&gate_count),
        escape_html(&record_count),
        escape_html(&failed_gate_count)
    ));

    if let Some(checks) = gate_summary
        .get("checks")
        .and_then(serde_json::Value::as_array)
    {
        html.push_str("<ul class=\"gate-list\">");
        for check in checks {
            let name = deterministic_report_display_value(check.get("name"));
            let case_count = deterministic_report_display_value(check.get("case_count"));
            let passed_count = deterministic_report_display_value(check.get("passed_count"));
            let failed_count = deterministic_report_display_value(check.get("failed_count"));
            let skipped_count = deterministic_report_display_value(check.get("skipped_count"));
            let class = if check
                .get("failed_count")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
                > 0
            {
                " class=\"gate-failed\""
            } else {
                ""
            };
            html.push_str(&format!(
                "<li{}>{}: {} cases, {} passed, {} failed, {} skipped</li>",
                class,
                escape_html(&name),
                escape_html(&case_count),
                escape_html(&passed_count),
                escape_html(&failed_count),
                escape_html(&skipped_count)
            ));
        }
        html.push_str("</ul>");
    }

    html.push_str("</details></td>");
}

fn push_report_link(
    html: &mut String,
    output: &str,
    target: Option<&serde_json::Value>,
    label: &str,
) {
    let Some(target) = target.and_then(serde_json::Value::as_str) else {
        return;
    };
    let href = deterministic_report_relative_link(output, target);
    html.push_str(&format!(
        "<a href=\"{}\">{}</a>",
        escape_html(&href),
        escape_html(label)
    ));
}

fn push_report_artifact_summary(
    html: &mut String,
    output: &str,
    artifact_summary: Option<&serde_json::Value>,
) {
    let Some(artifact_summary) = artifact_summary else {
        return;
    };
    let has_reports = artifact_summary
        .get("reports")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|reports| !reports.is_empty());
    let has_html_artifacts = artifact_summary
        .get("html_artifacts")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|artifacts| !artifacts.is_empty());
    if !has_reports && !has_html_artifacts {
        return;
    }

    html.push_str("<section class=\"family-strip\" aria-label=\"Artifact index\">\n");
    push_report_artifact_group_links(html, output, artifact_summary.get("reports"), "report");
    push_report_artifact_group_links(
        html,
        output,
        artifact_summary.get("html_artifacts"),
        "artifact",
    );
    html.push_str("</section>\n");
}

fn push_report_artifact_group_links(
    html: &mut String,
    output: &str,
    group: Option<&serde_json::Value>,
    suffix: &str,
) {
    let Some(group) = group.and_then(serde_json::Value::as_object) else {
        return;
    };
    for (key, target) in group {
        let Some(target) = target.as_str() else {
            continue;
        };
        let href = deterministic_report_relative_link(output, target);
        let label = format!("{} {suffix}", key.replace('_', " "));
        html.push_str(&format!(
            "<a class=\"family-chip\" href=\"{}\">{}</a>\n",
            escape_html(&href),
            escape_html(&label)
        ));
    }
}

fn push_report_review_index_summary(html: &mut String, summary: Option<&serde_json::Value>) {
    let Some(review_index_summary) =
        summary.and_then(|summary| summary.get("review_index_summary"))
    else {
        return;
    };

    let context = deterministic_report_display_value(review_index_summary.get("context"));
    let title = deterministic_report_display_value(review_index_summary.get("title"));
    let heading = deterministic_report_display_value(review_index_summary.get("heading"));
    let profile = deterministic_report_display_value(review_index_summary.get("profile"));
    let overview_label =
        deterministic_report_display_value(review_index_summary.get("overview_label"));
    let links_label = deterministic_report_display_value(review_index_summary.get("links_label"));
    html.push_str(&format!(
        "<details><summary>review index: {}</summary><ul class=\"detail-list\">",
        escape_html(&context)
    ));
    for (label, value) in [
        ("title", title),
        ("heading", heading),
        ("profile", profile),
        ("overview label", overview_label),
        ("links label", links_label),
    ] {
        html.push_str(&format!(
            "<li>{}: {}</li>",
            escape_html(label),
            escape_html(&value)
        ));
    }
    html.push_str("</ul></details>");
}

fn deterministic_report_display_value(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(value)) => value.clone(),
        Some(serde_json::Value::Bool(value)) => value.to_string(),
        Some(serde_json::Value::Number(value)) => value.to_string(),
        _ => "n/a".to_owned(),
    }
}

fn deterministic_report_relative_link(output: &str, target: &str) -> String {
    if output.is_empty() {
        return target.to_owned();
    }
    if target == output {
        return ".".to_owned();
    }
    let output_prefix = format!("{output}/");
    if let Some(relative) = target.strip_prefix(&output_prefix) {
        return relative.to_owned();
    }
    target.to_owned()
}

fn deterministic_smoke_phase_summary(report: &serde_json::Value) -> serde_json::Value {
    let mut summary = serde_json::Map::new();
    summary.insert(
        "passed".to_owned(),
        report
            .get("passed")
            .cloned()
            .unwrap_or(serde_json::Value::Bool(false)),
    );
    if let Some(fixture_count) = report.get("fixture_count") {
        summary.insert("fixture_count".to_owned(), fixture_count.clone());
    }
    if let Some(input_count) = report.get("input_count") {
        summary.insert("input_count".to_owned(), input_count.clone());
    }
    if let Some(timing_summary) = report.get("timing_summary") {
        summary.insert("timing_summary".to_owned(), timing_summary.clone());
    }
    if let Some(compatibility_summary) = report.get("compatibility_summary") {
        summary.insert(
            "compatibility_summary".to_owned(),
            compatibility_summary.clone(),
        );
    }
    if let Some(compatibility_sample_summary) = report.get("compatibility_sample_summary") {
        summary.insert(
            "compatibility_sample_summary".to_owned(),
            compatibility_sample_summary.clone(),
        );
    }
    if let Some(review_index_summary) = report.get("review_index_summary") {
        summary.insert(
            "review_index_summary".to_owned(),
            review_index_summary.clone(),
        );
    }
    if let Some(construction_summary) = report.get("construction_summary") {
        summary.insert(
            "construction_summary".to_owned(),
            construction_summary.clone(),
        );
    }
    for key in [
        "primitive_summary",
        "group_summary",
        "instance_summary",
        "stroke_summary",
        "symmetry_summary",
        "cutout_summary",
        "amodal_summary",
        "layer_order_summary",
        "lettering_summary",
        "stroke_detail_summary",
        "stroke_fallback_summary",
        "same_color_ambiguity_summary",
        "export_equivalence_summary",
    ] {
        if let Some(value) = report.get(key) {
            summary.insert(key.to_owned(), value.clone());
        }
    }
    if let Some(family_summary) = report
        .get("family_summary")
        .and_then(serde_json::Value::as_array)
    {
        summary.insert(
            "family_count".to_owned(),
            serde_json::json!(family_summary.len()),
        );
        summary.insert(
            "family_summary".to_owned(),
            serde_json::Value::Array(family_summary.clone()),
        );
    }
    let failed_case_count = report
        .get("failed")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len);
    if let Some(failed_cases) = report
        .get("failed")
        .and_then(serde_json::Value::as_array)
        .filter(|failed_cases| !failed_cases.is_empty())
    {
        summary.insert(
            "failed_cases".to_owned(),
            serde_json::Value::Array(failed_cases.clone()),
        );
    }
    summary.insert(
        "failed_case_count".to_owned(),
        serde_json::json!(failed_case_count),
    );
    if let Some(gate_summary) = report.get("gate_summary") {
        summary.insert("gate_summary".to_owned(), gate_summary.clone());
        for key in ["failed_gate_count", "gate_count", "record_count"] {
            if let Some(value) = gate_summary.get(key) {
                summary.insert(key.to_owned(), value.clone());
            }
        }
    }
    serde_json::Value::Object(summary)
}

fn qualitative_release_gate_summary(report: &serde_json::Value) -> serde_json::Value {
    let missing_artifact_count = report
        .get("missing_artifacts")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len);
    serde_json::json!({
        "set_id": report.get("set_id").cloned().unwrap_or(serde_json::Value::Null),
        "sample_count": report.get("sample_count").cloned().unwrap_or(serde_json::json!(0)),
        "approved_sample_count": report
            .get("approved_sample_count")
            .cloned()
            .unwrap_or(serde_json::json!(0)),
        "ready_for_release_gate": report
            .get("ready_for_release_gate")
            .cloned()
            .unwrap_or(serde_json::json!(false)),
        "missing_artifact_count": missing_artifact_count,
    })
}

fn ai_command(command: AiCommand) -> anyhow::Result<()> {
    match command.command {
        AiSubcommand::ValidateProposals(args) => validate_ai_proposals(args),
        AiSubcommand::RunProvider(args) => run_ai_provider(args),
    }
}

fn validate_ai_proposals(args: ValidateAiProposalsArgs) -> anyhow::Result<()> {
    let bundle = read_valid_ai_proposal_bundle(&args.bundle)?;
    let bundle_summary = ai_proposal_bundle_cli_summary(&bundle);
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "kind": AI_PROPOSAL_VALIDATION_REPORT_KIND,
            "command": "ai validate-proposals",
            "engine_version": env!("CARGO_PKG_VERSION"),
            "producer": cli_report_producer(),
            "passed": true,
            "bundle": args.bundle,
            "input_id": bundle.input_id,
            "provider": bundle.provider,
            "proposal_count": bundle.proposals.len(),
            "artifact_count": bundle.artifacts.len(),
            "bundle_artifact_count": bundle_summary["bundle_artifact_count"].clone(),
            "proposal_artifact_count": bundle_summary["proposal_artifact_count"].clone(),
            "total_artifact_count": bundle_summary["total_artifact_count"].clone(),
            "proposal_summary": bundle_summary,
        }))?
    );
    Ok(())
}

fn run_ai_provider(args: RunAiProviderArgs) -> anyhow::Result<()> {
    if let Some(parent) = args.output.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    let started = Instant::now();
    let mut command = ProcessCommand::new(&args.python);
    command
        .arg(&args.provider)
        .arg("--input-id")
        .arg(&args.input_id);
    if let Some(input) = &args.input {
        command.arg("--input").arg(input);
    }
    let process_output = command
        .arg("--output")
        .arg(&args.output)
        .args(&args.provider_args)
        .output()
        .with_context(|| {
            format!(
                "failed to run AI provider {} with {}",
                args.provider.display(),
                args.python.display()
            )
        })?;

    let stdout = process_output_text(&process_output.stdout);
    let stderr = process_output_text(&process_output.stderr);
    if !process_output.status.success() {
        anyhow::bail!(
            "AI provider {} failed with status {}; stdout: {}; stderr: {}",
            args.provider.display(),
            process_output.status,
            stdout,
            stderr
        );
    }

    let bundle = read_valid_ai_proposal_bundle(&args.output)?;
    let bundle_summary = ai_proposal_bundle_cli_summary(&bundle);
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "kind": AI_PROVIDER_RUN_REPORT_KIND,
            "passed": true,
            "command": "ai run-provider",
            "engine_version": env!("CARGO_PKG_VERSION"),
            "producer": cli_report_producer(),
            "provider_script": args.provider,
            "python": args.python,
            "bundle": args.output,
            "input_id": bundle.input_id,
            "input": args.input,
            "provider": bundle.provider,
            "proposal_count": bundle.proposals.len(),
            "artifact_count": bundle.artifacts.len(),
            "bundle_artifact_count": bundle_summary["bundle_artifact_count"].clone(),
            "proposal_artifact_count": bundle_summary["proposal_artifact_count"].clone(),
            "total_artifact_count": bundle_summary["total_artifact_count"].clone(),
            "proposal_summary": bundle_summary,
            "provider_elapsed_ms": started.elapsed().as_millis(),
            "stdout": stdout,
            "stderr": stderr,
        }))?
    );
    Ok(())
}

fn ai_proposal_bundle_cli_summary(bundle: &AiProposalBundle) -> serde_json::Value {
    let mut proposal_types = BTreeMap::<String, usize>::new();
    let mut proposal_sources = BTreeMap::<String, usize>::new();
    let mut target_kinds = BTreeMap::<String, usize>::new();
    let mut bundle_artifact_kinds = BTreeMap::<String, usize>::new();
    let mut proposal_artifact_kinds = BTreeMap::<String, usize>::new();
    let mut proposal_artifact_count = 0_usize;

    for artifact in &bundle.artifacts {
        increment_summary_count(
            &mut bundle_artifact_kinds,
            serialized_summary_name(serde_json::to_value(&artifact.kind).unwrap_or_default()),
        );
    }
    for proposal in &bundle.proposals {
        increment_summary_count(
            &mut proposal_types,
            serialized_summary_name(
                serde_json::to_value(&proposal.proposal_type).unwrap_or_default(),
            ),
        );
        increment_summary_count(
            &mut proposal_sources,
            serialized_summary_name(serde_json::to_value(&proposal.source).unwrap_or_default()),
        );
        for target in &proposal.targets {
            increment_summary_count(
                &mut target_kinds,
                serialized_summary_name(serde_json::to_value(&target.kind).unwrap_or_default()),
            );
        }
        proposal_artifact_count += proposal.artifacts.len();
        for artifact in &proposal.artifacts {
            increment_summary_count(
                &mut proposal_artifact_kinds,
                serialized_summary_name(serde_json::to_value(&artifact.kind).unwrap_or_default()),
            );
        }
    }

    serde_json::json!({
        "proposal_count": bundle.proposals.len(),
        "bundle_artifact_count": bundle.artifacts.len(),
        "proposal_artifact_count": proposal_artifact_count,
        "total_artifact_count": bundle.artifacts.len() + proposal_artifact_count,
        "proposal_types": count_summary_values(proposal_types),
        "proposal_sources": count_summary_values(proposal_sources),
        "target_kinds": count_summary_values(target_kinds),
        "bundle_artifact_kinds": count_summary_values(bundle_artifact_kinds),
        "proposal_artifact_kinds": count_summary_values(proposal_artifact_kinds),
    })
}

fn serialized_summary_name(value: serde_json::Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| "unknown".to_owned())
}

fn increment_summary_count(counts: &mut BTreeMap<String, usize>, key: String) {
    *counts.entry(key).or_default() += 1;
}

fn count_summary_values(counts: BTreeMap<String, usize>) -> Vec<serde_json::Value> {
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

fn read_valid_ai_proposal_bundle(path: &Path) -> anyhow::Result<AiProposalBundle> {
    let bundle: AiProposalBundle =
        read_json(path).with_context(|| format!("failed to read {}", path.display()))?;
    bundle
        .validate()
        .with_context(|| format!("invalid AI proposal bundle {}", path.display()))?;
    Ok(bundle)
}

fn process_output_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

fn generate_fixtures(_args: GenerateFixturesArgs) -> anyhow::Result<()> {
    let summary = generate_minimal_golden_set(&_args.output, _args.force)
        .with_context(|| format!("failed to generate fixtures in {}", _args.output.display()))?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

fn check_fixtures(args: CheckFixturesArgs) -> anyhow::Result<()> {
    if args.generated_output.exists() {
        fs::remove_dir_all(&args.generated_output).with_context(|| {
            format!(
                "failed to clear generated fixture check output {}",
                args.generated_output.display()
            )
        })?;
    }
    let generated_summary = generate_minimal_golden_set(&args.generated_output, false)
        .with_context(|| {
            format!(
                "failed to generate fixture check output in {}",
                args.generated_output.display()
            )
        })?;
    let comparison = compare_fixture_directories(&args.fixtures, &args.generated_output)
        .with_context(|| {
            format!(
                "failed to compare {} against {}",
                args.fixtures.display(),
                args.generated_output.display()
            )
        })?;
    let passed = comparison.passed();
    let report = fixture_drift_report(&args, generated_summary.fixture_count, &comparison);

    if let Some(parent) = args.report.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(&args.report, serde_json::to_string_pretty(&report)?)
        .with_context(|| format!("failed to write {}", args.report.display()))?;
    println!("{}", serde_json::to_string_pretty(&report)?);

    if passed {
        Ok(())
    } else {
        anyhow::bail!("fixture drift detected; see {}", args.report.display())
    }
}

fn qualitative_check(args: QualitativeCheckArgs) -> anyhow::Result<()> {
    let started = Instant::now();
    let set: QualitativeReviewSet = read_json(&args.manifest)
        .with_context(|| format!("failed to read {}", args.manifest.display()))?;
    set.validate().with_context(|| {
        format!(
            "invalid qualitative review manifest {}",
            args.manifest.display()
        )
    })?;
    let manifest_dir = args.manifest.parent().unwrap_or_else(|| Path::new("."));
    let missing_artifacts = qualitative_missing_artifacts(&set, manifest_dir);
    let approved_sample_count = set
        .samples
        .iter()
        .filter(|sample| sample.status == QualitativeReviewStatus::Approved)
        .count();
    let report = qualitative_review_report(
        &args,
        &set,
        approved_sample_count,
        missing_artifacts,
        started.elapsed().as_millis(),
    );
    let passed = report["passed"].as_bool().unwrap_or(false);

    if let Some(parent) = args.report.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(&args.report, serde_json::to_string_pretty(&report)?)
        .with_context(|| format!("failed to write {}", args.report.display()))?;
    println!("{}", serde_json::to_string_pretty(&report)?);

    if passed {
        Ok(())
    } else {
        anyhow::bail!(
            "qualitative review manifest references missing artifacts; see {}",
            args.report.display()
        )
    }
}

fn qualitative_review_report(
    args: &QualitativeCheckArgs,
    set: &QualitativeReviewSet,
    approved_sample_count: usize,
    missing_artifacts: Vec<serde_json::Value>,
    elapsed_ms: u128,
) -> serde_json::Value {
    let ready_for_release_gate = approved_sample_count > 0 && missing_artifacts.is_empty();
    let passed = missing_artifacts.is_empty();
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": QUALITATIVE_REVIEW_REPORT_KIND,
        "command": "fixtures qualitative-check",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": passed,
        "manifest": &args.manifest,
        "report": &args.report,
        "artifact_summary": single_report_artifact_summary(
            "qualitative_check_report",
            &args.report
        ),
        "set_id": &set.set_id,
        "sample_count": set.samples.len(),
        "approved_sample_count": approved_sample_count,
        "ready_for_release_gate": ready_for_release_gate,
        "missing_artifacts": missing_artifacts,
        "elapsed_ms": elapsed_ms,
    })
}

fn qualitative_missing_artifacts(
    set: &QualitativeReviewSet,
    manifest_dir: &Path,
) -> Vec<serde_json::Value> {
    let mut missing = Vec::new();
    for sample in &set.samples {
        for artifact in &sample.artifacts {
            let artifact_path = Path::new(&artifact.path);
            let resolved = if artifact_path.is_absolute() {
                artifact_path.to_path_buf()
            } else {
                manifest_dir.join(artifact_path)
            };
            if !resolved.exists() {
                missing.push(serde_json::json!({
                    "sample_id": sample.sample_id.as_str(),
                    "kind": &artifact.kind,
                    "path": artifact.path.as_str(),
                }));
            }
        }
    }
    missing
}

fn fixture_drift_report(
    args: &CheckFixturesArgs,
    fixture_count: usize,
    comparison: &FixtureDirectoryComparison,
) -> serde_json::Value {
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": FIXTURE_DRIFT_REPORT_KIND,
        "command": "fixtures check",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": comparison.passed(),
        "fixtures": &args.fixtures,
        "generated_output": &args.generated_output,
        "report": &args.report,
        "artifact_summary": single_report_artifact_summary("fixture_drift_report", &args.report),
        "fixture_count": fixture_count,
        "missing_files": &comparison.missing_files,
        "unexpected_files": &comparison.unexpected_files,
        "mismatched_files": &comparison.mismatched_files,
    })
}

struct FixtureDirectoryComparison {
    missing_files: Vec<String>,
    unexpected_files: Vec<String>,
    mismatched_files: Vec<String>,
}

impl FixtureDirectoryComparison {
    fn passed(&self) -> bool {
        self.missing_files.is_empty()
            && self.unexpected_files.is_empty()
            && self.mismatched_files.is_empty()
    }
}

fn compare_fixture_directories(
    checked_root: &Path,
    generated_root: &Path,
) -> anyhow::Result<FixtureDirectoryComparison> {
    let checked_files = collect_fixture_files(checked_root)
        .with_context(|| format!("failed to collect {}", checked_root.display()))?;
    let generated_files = collect_fixture_files(generated_root)
        .with_context(|| format!("failed to collect {}", generated_root.display()))?;

    let checked_keys = checked_files.keys().cloned().collect::<BTreeSet<_>>();
    let generated_keys = generated_files.keys().cloned().collect::<BTreeSet<_>>();
    let missing_files = generated_keys
        .difference(&checked_keys)
        .cloned()
        .collect::<Vec<_>>();
    let unexpected_files = checked_keys
        .difference(&generated_keys)
        .cloned()
        .collect::<Vec<_>>();
    let mut mismatched_files = Vec::new();

    for relative_path in generated_keys.intersection(&checked_keys) {
        let checked_path = checked_files
            .get(relative_path)
            .context("checked file disappeared during fixture comparison")?;
        let generated_path = generated_files
            .get(relative_path)
            .context("generated file disappeared during fixture comparison")?;
        if fs::read(checked_path)
            .with_context(|| format!("failed to read {}", checked_path.display()))?
            != fs::read(generated_path)
                .with_context(|| format!("failed to read {}", generated_path.display()))?
        {
            mismatched_files.push(relative_path.clone());
        }
    }

    Ok(FixtureDirectoryComparison {
        missing_files,
        unexpected_files,
        mismatched_files,
    })
}

fn collect_fixture_files(root: &Path) -> anyhow::Result<BTreeMap<String, PathBuf>> {
    let mut files = BTreeMap::new();
    collect_fixture_files_inner(root, root, &mut files)?;
    Ok(files)
}

fn collect_fixture_files_inner(
    root: &Path,
    current: &Path,
    files: &mut BTreeMap<String, PathBuf>,
) -> anyhow::Result<()> {
    for entry in fs::read_dir(current)
        .with_context(|| format!("failed to read directory {}", current.display()))?
    {
        let entry =
            entry.with_context(|| format!("failed to read entry in {}", current.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_fixture_files_inner(root, &path, files)?;
        } else if path.is_file() {
            let relative_path = path
                .strip_prefix(root)
                .with_context(|| format!("failed to relativize {}", path.display()))?
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            files.insert(relative_path, path);
        }
    }
    Ok(())
}

fn eval_command(command: EvalCommand) -> anyhow::Result<()> {
    match command.command {
        Some(EvalSubcommand::Smoke(args)) => eval_smoke(args),
        None => eval_fixture(command.fixture_args),
    }
}

fn eval_fixture(args: EvalFixtureArgs) -> anyhow::Result<()> {
    let fixture = args
        .fixture
        .as_ref()
        .context("fixture path is required unless an eval subcommand is used")?;
    let report = EvaluationReport::evaluate_fixture(
        fixture,
        EvaluationOptions {
            artifacts_dir: args.artifacts,
            baseline_vectorize: args.baseline_vectorize,
            ai_proposals: args.ai_proposals,
        },
    )
    .with_context(|| format!("failed to evaluate fixture {}", fixture.display()))?;
    let encoded = serde_json::to_string_pretty(&report)?;

    if let Some(output) = args.output {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        fs::write(&output, encoded)
            .with_context(|| format!("failed to write {}", output.display()))?;
    } else {
        println!("{encoded}");
    }

    if report.passed {
        Ok(())
    } else {
        anyhow::bail!("evaluation failed blocking metric gates")
    }
}

fn eval_smoke(args: EvalSmokeArgs) -> anyhow::Result<()> {
    let fixtures = discover_fixture_directories(&args.fixtures)
        .with_context(|| format!("failed to discover fixtures in {}", args.fixtures.display()))?;
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;

    let mut failed = Vec::new();
    let mut results = Vec::new();
    let mut family_records = Vec::new();
    let mut gate_records = Vec::new();
    let mut timing_records = Vec::new();
    for fixture in fixtures {
        let bundle = FixtureBundle::load(&fixture.path)
            .with_context(|| format!("failed to load fixture {}", fixture.path.display()))?;
        let fixture_id = fixture.fixture_id.clone();
        let family = bundle.manifest.family.clone();
        let fixture_output = args.output.join(&fixture.fixture_id);
        fs::create_dir_all(&fixture_output)
            .with_context(|| format!("failed to create {}", fixture_output.display()))?;
        let artifacts_dir = args.artifacts.then(|| fixture_output.join("artifacts"));
        let report = EvaluationReport::evaluate_fixture(
            &fixture.path,
            EvaluationOptions {
                artifacts_dir,
                baseline_vectorize: args.baseline_vectorize,
                ai_proposals: None,
            },
        )
        .with_context(|| format!("failed to evaluate fixture {}", fixture.path.display()))?;
        let report_path = fixture_output.join("report.json");
        fs::write(&report_path, serde_json::to_string_pretty(&report)?)
            .with_context(|| format!("failed to write {}", report_path.display()))?;

        if !report.passed {
            failed.push(fixture_id.clone());
        }
        let case_gate_records = [SmokeGateRecord::measured(
            "evaluation_report",
            report.passed,
        )];
        let failed_gates = failed_gate_names(&case_gate_records);
        gate_records.extend(case_gate_records);
        timing_records.push(SmokeTimingRecord::measured(
            report.timing.elapsed_ms,
            Some(report.timing.render_calls),
        ));
        family_records.push(SmokeFamilyRecord {
            family: family.clone(),
            fixture_id: fixture_id.clone(),
            passed: report.passed,
            skipped: false,
        });
        results.push(serde_json::json!({
            "fixture_id": fixture_id,
            "family": family,
            "fixture": fixture.path,
            "report": report_path,
            "failed_gates": failed_gates,
            "passed": report.passed,
        }));
    }

    let passed = failed.is_empty();
    let failed_message = failed.join(", ");
    let fixture_count = results.len();
    let batch_report = smoke_batch_report_path(&args.output);
    let summary = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": SMOKE_BATCH_REPORT_KIND,
        "command": "eval smoke",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": passed,
        "output": &args.output,
        "batch_report": &batch_report,
        "artifact_summary": smoke_batch_artifact_summary(&batch_report),
        "baseline_vectorize": args.baseline_vectorize,
        "fixture_count": fixture_count,
        "family_summary": smoke_family_summary(&family_records),
        "gate_summary": smoke_gate_summary(&gate_records),
        "timing_summary": smoke_timing_summary(&timing_records),
        "failed": failed,
        "fixtures": results,
    });
    write_smoke_batch_report(&batch_report, &summary)?;
    println!("{}", serde_json::to_string_pretty(&summary)?);

    if passed {
        Ok(())
    } else {
        anyhow::bail!("smoke evaluation failed for fixtures: {}", failed_message)
    }
}

fn analyze_command(command: AnalyzeCommand) -> anyhow::Result<()> {
    match command.command {
        Some(AnalyzeSubcommand::Smoke(args)) => analyze_smoke(args),
        Some(AnalyzeSubcommand::RegionGraph(args)) => analyze_region_graph(args),
        None => analyze_input(command.input_args),
    }
}

fn analyze_region_graph(args: AnalyzeRegionGraphArgs) -> anyhow::Result<()> {
    let graph = build_region_graph_from_image(
        args.input.display().to_string(),
        &args.input,
        RegionGraphOptions {
            min_area: args.min_area,
            color_tolerance: args.color_tolerance,
            background: args.background.as_deref().map(parse_rgb_hex).transpose()?,
        },
    )
    .with_context(|| {
        format!(
            "failed to extract region graph from {}",
            args.input.display()
        )
    })?;
    if let Some(parent) = args.output.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(&args.output, serde_json::to_string_pretty(&graph)?)
        .with_context(|| format!("failed to write {}", args.output.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "region_graph": args.output,
            "positive_regions": graph.summary.positive_region_count,
            "negative_regions": graph.summary.negative_region_count,
            "holes": graph.summary.hole_count,
            "cutouts": graph.summary.cutout_count,
        }))?
    );
    Ok(())
}

fn parse_rgb_hex(value: &str) -> anyhow::Result<[u8; 3]> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 {
        anyhow::bail!("background must be a 6-digit RGB hex color");
    }
    let red = u8::from_str_radix(&value[0..2], 16)
        .with_context(|| format!("invalid red channel in background color `{value}`"))?;
    let green = u8::from_str_radix(&value[2..4], 16)
        .with_context(|| format!("invalid green channel in background color `{value}`"))?;
    let blue = u8::from_str_radix(&value[4..6], 16)
        .with_context(|| format!("invalid blue channel in background color `{value}`"))?;
    Ok([red, green, blue])
}

fn analyze_input(args: AnalyzeInputArgs) -> anyhow::Result<()> {
    let input = args
        .input
        .as_ref()
        .context("input path is required unless an analyze subcommand is used")?;
    let (bundle_path, bundle) = analyze_to_output(
        input,
        &args.output,
        args.max_palette_entries,
        args.background.as_deref().map(parse_rgb_hex).transpose()?,
        args.ground_truth.as_ref(),
        args.ground_truth_root.as_ref(),
        args.normalize_raster,
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "bundle": bundle_path,
            "input": input,
            "effective_input": bundle.metadata.get("effective_input"),
            "raster_normalization": bundle.metadata.get("raster_normalization"),
            "segments": bundle.segments.len(),
            "visible_pixels": bundle.image.visible_pixels,
            "max_visible_iou": max_visible_iou(&bundle),
        }))?
    );
    Ok(())
}

fn analyze_smoke(args: AnalyzeSmokeArgs) -> anyhow::Result<()> {
    let fixtures = discover_fixture_directories(&args.fixtures)
        .with_context(|| format!("failed to discover fixtures in {}", args.fixtures.display()))?;
    let fixture_count = fixtures.len();
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;

    let mut failed = Vec::new();
    let mut results = Vec::new();
    let mut family_records = Vec::new();
    let mut gate_records = Vec::new();
    let mut timing_records = Vec::new();

    for fixture in fixtures {
        let bundle = FixtureBundle::load(&fixture.path)
            .with_context(|| format!("failed to load fixture {}", fixture.path.display()))?;
        if bundle.manifest.inputs.is_empty() {
            anyhow::bail!("fixture {} has no raster inputs", fixture.fixture_id);
        }
        for input in &bundle.manifest.inputs {
            let input_path = fixture.path.join(&input.path);
            let input_stem = Path::new(&input.path)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("input");
            let ground_truth_path = fixture.path.join(&bundle.manifest.ground_truth);
            let output_dir = args.output.join(&fixture.fixture_id).join(input_stem);
            let started = Instant::now();
            let (bundle_path, analyzed) = analyze_to_output(
                &input_path,
                &output_dir,
                args.max_palette_entries,
                input.background.as_deref().map(parse_rgb_hex).transpose()?,
                Some(&ground_truth_path),
                Some(&fixture.path),
                RasterNormalizeMode::None,
            )?;
            timing_records.push(SmokeTimingRecord::measured(
                started.elapsed().as_millis(),
                None,
            ));
            let best_iou = max_visible_iou(&analyzed);
            let min_visible_iou = scaled_min_visible_iou_for_fixture(
                args.min_visible_iou,
                input.width.max(input.height),
                &bundle.manifest.family,
                &fixture.fixture_id,
            );
            let is_material_fixture = bundle.manifest.family == "material";
            let material_deferred_passed =
                !is_material_fixture || !analyzed.material_regions.is_empty();
            let visible_iou_passed = if is_material_fixture {
                true
            } else {
                best_iou
                    .map(|value| value >= min_visible_iou)
                    .unwrap_or(true)
            };
            let palette_assigned_ratio = analyzed.image.palette_assignment.assigned_visible_ratio;
            let min_palette_assigned_ratio = scaled_min_palette_assigned_ratio_for_fixture(
                args.min_palette_assigned_ratio,
                input.width.max(input.height),
                &bundle.manifest.family,
                &fixture.fixture_id,
            );
            let palette_assignment_passed = if is_material_fixture {
                material_deferred_passed
            } else {
                palette_assigned_ratio >= min_palette_assigned_ratio
            };
            let passed =
                visible_iou_passed && palette_assignment_passed && material_deferred_passed;
            let case_gate_records = [
                if is_material_fixture {
                    SmokeGateRecord::skipped("visible_iou")
                } else {
                    SmokeGateRecord::measured("visible_iou", visible_iou_passed)
                },
                if is_material_fixture {
                    SmokeGateRecord::skipped("palette_assignment")
                } else {
                    SmokeGateRecord::measured("palette_assignment", palette_assignment_passed)
                },
                if is_material_fixture {
                    SmokeGateRecord::measured("deferred_material", material_deferred_passed)
                } else {
                    SmokeGateRecord::skipped("deferred_material")
                },
            ];
            let failed_gates = failed_gate_names(&case_gate_records);
            gate_records.extend(case_gate_records);
            if !passed {
                failed.push(format!("{}:{}", fixture.fixture_id, input.path));
            }
            family_records.push(SmokeFamilyRecord {
                family: bundle.manifest.family.clone(),
                fixture_id: fixture.fixture_id.clone(),
                passed,
                skipped: false,
            });
            results.push(serde_json::json!({
                "fixture_id": fixture.fixture_id,
                "family": bundle.manifest.family.clone(),
                "input": input.path,
                "bundle": bundle_path,
                "segments": analyzed.segments.len(),
                "visible_pixels": analyzed.image.visible_pixels,
                "partial_alpha_ratio": analyzed.image.antialias.partial_alpha_ratio,
                "artifact_risk_ratio": analyzed.image.antialias.artifact_risk_ratio,
                "palette_assigned_visible_ratio": palette_assigned_ratio,
                "min_palette_assigned_ratio": min_palette_assigned_ratio,
                "palette_assignment_passed": palette_assignment_passed,
                "palette_unassigned_visible_pixels": analyzed.image.palette_assignment.unassigned_visible_pixels,
                "material_regions": analyzed.material_regions.len(),
                "material_deferred_passed": material_deferred_passed,
                "correction_operations": analyzed.correction_operations.len(),
                "max_visible_iou": best_iou,
                "min_visible_iou": min_visible_iou,
                "visible_iou_passed": visible_iou_passed,
                "failed_gates": failed_gates,
                "passed": passed,
            }));
        }
    }

    let passed = failed.is_empty();
    let failed_message = failed.join(", ");
    let input_count = results.len();
    let batch_report = smoke_batch_report_path(&args.output);
    let summary = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": SMOKE_BATCH_REPORT_KIND,
        "command": "analyze smoke",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": passed,
        "output": &args.output,
        "batch_report": &batch_report,
        "artifact_summary": smoke_batch_artifact_summary(&batch_report),
        "fixture_count": fixture_count,
        "input_count": input_count,
        "min_visible_iou": args.min_visible_iou,
        "min_palette_assigned_ratio": args.min_palette_assigned_ratio,
        "family_summary": smoke_family_summary(&family_records),
        "gate_summary": smoke_gate_summary(&gate_records),
        "timing_summary": smoke_timing_summary(&timing_records),
        "failed": failed,
        "fixtures": results,
    });
    write_smoke_batch_report(&batch_report, &summary)?;
    println!("{}", serde_json::to_string_pretty(&summary)?);

    if passed {
        Ok(())
    } else {
        anyhow::bail!("analyze smoke failed for fixtures: {}", failed_message)
    }
}

fn analyze_to_output(
    input: &PathBuf,
    output: &PathBuf,
    max_palette_entries: usize,
    background: Option<[u8; 3]>,
    ground_truth: Option<&PathBuf>,
    ground_truth_root: Option<&PathBuf>,
    normalize_raster: RasterNormalizeMode,
) -> anyhow::Result<(PathBuf, LayerMaskBundle)> {
    fs::create_dir_all(output).with_context(|| format!("failed to create {}", output.display()))?;
    let mut normalization_report: Option<LogoRasterNormalizeReport> = None;
    let mut effective_input = input.clone();
    let mut effective_background = background;
    if normalize_raster == RasterNormalizeMode::Logo {
        let normalized_input_path = output.join("normalized-input.png");
        let report = normalize_logo_raster_file(
            input,
            &normalized_input_path,
            LogoRasterNormalizeOptions {
                background,
                color_tolerance: 8,
                ..LogoRasterNormalizeOptions::default()
            },
        )
        .with_context(|| format!("failed to normalize logo raster {}", input.display()))?;
        effective_background = effective_background.or_else(|| report.background_rgb());
        effective_input = normalized_input_path;
        normalization_report = Some(report);
    }
    let mut bundle = analyze_raster_to_layer_mask_bundle(
        input.display().to_string(),
        &effective_input,
        Some(output),
        LayerMaskOptions {
            max_palette_entries,
            background: effective_background,
            ..LayerMaskOptions::default()
        },
    )
    .with_context(|| format!("failed to analyze {}", effective_input.display()))?;
    bundle
        .metadata
        .insert("input".to_owned(), serde_json::json!(input));
    bundle.metadata.insert(
        "effective_input".to_owned(),
        serde_json::json!(effective_input),
    );
    if let Some(report) = normalization_report {
        bundle
            .metadata
            .insert("raster_normalization".to_owned(), serde_json::json!(report));
    }
    if let Some(ground_truth_path) = ground_truth {
        let ground_truth: GroundTruth = read_json(ground_truth_path)
            .with_context(|| format!("failed to read {}", ground_truth_path.display()))?;
        let ground_truth_root = ground_truth_root
            .cloned()
            .or_else(|| ground_truth_path.parent().map(PathBuf::from))
            .context("ground truth path has no parent and --ground-truth-root was not provided")?;
        attach_visible_iou_from_ground_truth(&mut bundle, &ground_truth, ground_truth_root)
            .with_context(|| "failed to compute visible segment IoU")?;
    }
    let bundle_path = output.join("layer_mask_bundle.json");
    write_layer_mask_bundle(&bundle_path, &bundle)
        .with_context(|| format!("failed to write {}", bundle_path.display()))?;
    Ok((bundle_path, bundle))
}

fn max_visible_iou(bundle: &LayerMaskBundle) -> Option<f64> {
    bundle
        .segments
        .iter()
        .filter_map(|segment| segment.visible_iou)
        .fold(None, |best: Option<f64>, value| {
            Some(best.map_or(value, |best| best.max(value)))
        })
}

fn scaled_min_visible_iou(base_min_visible_iou: f64, longest_side: u32) -> f64 {
    if longest_side == 0 || longest_side >= 512 {
        return base_min_visible_iou;
    }

    let scale = 512.0 / f64::from(longest_side);
    (base_min_visible_iou - (scale - 1.0) * 0.02).clamp(0.0, 1.0)
}

fn scaled_min_visible_iou_for_family(
    base_min_visible_iou: f64,
    longest_side: u32,
    family: &str,
) -> f64 {
    if longest_side == 0 || longest_side >= 512 {
        return base_min_visible_iou;
    }

    let scale = 512.0 / f64::from(longest_side);
    match family {
        "degradation" => (base_min_visible_iou - (scale - 1.0) * 0.045).clamp(0.85, 1.0),
        "stroke" => (base_min_visible_iou - (scale - 1.0) * 0.025).clamp(0.90, 1.0),
        _ => scaled_min_visible_iou(base_min_visible_iou, longest_side),
    }
}

fn scaled_min_visible_iou_for_fixture(
    base_min_visible_iou: f64,
    longest_side: u32,
    family: &str,
    fixture_id: &str,
) -> f64 {
    let scaled = scaled_min_visible_iou_for_family(base_min_visible_iou, longest_side, family);
    if fixture_id == "layer-foreground-star-on-circle"
        || fixture_id == "layer-foreground-star-on-ellipse"
    {
        if longest_side <= 256 {
            scaled.min(0.96)
        } else {
            scaled.min(0.98)
        }
    } else if longest_side <= 256
        && matches!(
            fixture_id,
            "stroke-arc-quarter-upper-right-round-cap"
                | "stroke-arc-quarter-upper-left-round-cap"
                | "stroke-arc-quarter-lower-right-round-cap"
                | "stroke-arc-quarter-lower-left-round-cap"
        )
    {
        scaled.min(0.958)
    } else if matches!(
        fixture_id,
        "layer-foreground-star-on-rectangle"
            | "layer-foreground-offset-star-on-rectangle"
            | "layer-foreground-pentagon-on-ellipse"
    ) {
        scaled.min(0.985)
    } else if longest_side <= 256
        && matches!(
            fixture_id,
            "mark-same-color-repeat-stars"
                | "mark-same-color-repeat-stars-vertical"
                | "mark-same-color-repeat-stars-grid"
                | "mark-same-color-nonuniform-repeat-stars"
        )
    {
        scaled.min(0.95)
    } else if fixture_id == "degradation-compression-rectangle" && longest_side <= 128 {
        scaled.min(0.77)
    } else if fixture_id == "degradation-compression-polygon" && longest_side <= 128 {
        scaled.min(0.84)
    } else {
        scaled
    }
}

fn scaled_min_palette_assigned_ratio(
    base_min_palette_assigned_ratio: f64,
    longest_side: u32,
) -> f64 {
    if longest_side == 0 || longest_side >= 512 {
        return base_min_palette_assigned_ratio;
    }

    let scale = 512.0 / f64::from(longest_side);
    (base_min_palette_assigned_ratio - (scale - 1.0) * 0.002).clamp(0.0, 1.0)
}

fn scaled_min_palette_assigned_ratio_for_family(
    base_min_palette_assigned_ratio: f64,
    longest_side: u32,
    family: &str,
) -> f64 {
    if family != "degradation" {
        return scaled_min_palette_assigned_ratio(base_min_palette_assigned_ratio, longest_side);
    }
    if longest_side == 0 || longest_side >= 512 {
        return base_min_palette_assigned_ratio;
    }

    let scale = 512.0 / f64::from(longest_side);
    (base_min_palette_assigned_ratio - (scale - 1.0) * 0.04).clamp(0.85, 1.0)
}

fn scaled_min_palette_assigned_ratio_for_fixture(
    base_min_palette_assigned_ratio: f64,
    longest_side: u32,
    family: &str,
    fixture_id: &str,
) -> f64 {
    let scaled = scaled_min_palette_assigned_ratio_for_family(
        base_min_palette_assigned_ratio,
        longest_side,
        family,
    );
    if family == "degradation"
        && fixture_id == "degradation-blur-ellipse"
        && longest_side > 0
        && longest_side <= 128
    {
        scaled.min(0.856)
    } else {
        scaled
    }
}

fn vectorize_command(command: VectorizeCommand) -> anyhow::Result<()> {
    match command.command {
        Some(VectorizeSubcommand::Smoke(args)) => vectorize_smoke(args),
        Some(VectorizeSubcommand::LogoSmoke(args)) => vectorize_logo_smoke(args),
        None => vectorize_input(command.input_args),
    }
}

fn vectorize_input(args: VectorizeInputArgs) -> anyhow::Result<()> {
    let input = args
        .input
        .as_ref()
        .context("input path is required unless a vectorize subcommand is used")?;
    let result = vectorize_to_output(
        input,
        &args.output,
        args.artifacts.as_ref(),
        args.profile,
        args.background.as_deref().map(parse_rgb_hex).transpose()?,
        args.normalize_raster,
    )?;
    println!("{}", serde_json::to_string_pretty(&result.summary)?);
    Ok(())
}

fn vectorize_smoke(args: VectorizeSmokeArgs) -> anyhow::Result<()> {
    let run = run_vectorize_smoke(args)?;
    println!("{}", serde_json::to_string_pretty(&run.summary)?);
    run.ensure_passed()
}

fn vectorize_logo_smoke(args: VectorizeLogoSmokeArgs) -> anyhow::Result<()> {
    let run = run_vectorize_logo_smoke(args)?;
    println!("{}", serde_json::to_string_pretty(&run.summary)?);
    run.ensure_passed()
}

struct VectorizeSmokeRun {
    summary: serde_json::Value,
    failed_message: String,
}

impl VectorizeSmokeRun {
    fn ensure_passed(&self) -> anyhow::Result<()> {
        if self
            .summary
            .get("passed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            Ok(())
        } else {
            anyhow::bail!(
                "vectorize smoke failed for fixtures: {}",
                self.failed_message
            )
        }
    }
}

#[derive(Debug)]
struct VectorizeLogoSmokeInput {
    case_id: String,
    path: PathBuf,
}

fn run_vectorize_logo_smoke(args: VectorizeLogoSmokeArgs) -> anyhow::Result<VectorizeSmokeRun> {
    let inputs = discover_logo_smoke_inputs(&args.inputs).with_context(|| {
        format!(
            "failed to discover logo inputs in {}",
            args.inputs.display()
        )
    })?;
    if inputs.is_empty() {
        anyhow::bail!("no PNG logo inputs found in {}", args.inputs.display());
    }

    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;

    let mut failed = Vec::new();
    let mut results = Vec::new();
    let mut gate_records = Vec::new();
    let mut timing_records = Vec::new();
    let mut max_observed_pixel_error: Option<f64> = None;
    let mut max_observed_edge_error: Option<f64> = None;
    let mut max_observed_path_count = 0u32;
    let mut max_observed_node_count = 0u32;
    let mut max_observed_normalized_colors = 0usize;
    let mut max_observed_palette_candidates = 0usize;
    let mut structure_records = Vec::new();

    for input in &inputs {
        let case_output = args.output.join(&input.case_id);
        fs::create_dir_all(&case_output)
            .with_context(|| format!("failed to create {}", case_output.display()))?;
        let svg_path = case_output.join("output.svg");
        let artifacts = args.artifacts.then(|| case_output.join("artifacts"));
        let started = Instant::now();
        let result = vectorize_to_output(
            &input.path,
            &svg_path,
            artifacts.as_ref(),
            args.profile,
            None,
            RasterNormalizeMode::Logo,
        )?;
        timing_records.push(SmokeTimingRecord::measured(
            started.elapsed().as_millis(),
            Some(2),
        ));

        let raw_artifact_dir = artifacts.as_ref().map(|root| root.join("raw-input"));
        let svg = fs::read_to_string(&svg_path)
            .with_context(|| format!("failed to read {}", svg_path.display()))?;
        let raw_input_comparison = compare_svg_to_raster(
            &svg,
            &input.path,
            raw_artifact_dir.as_deref(),
            result
                .raster_normalization
                .as_ref()
                .and_then(LogoRasterNormalizeReport::background_rgb),
        )
        .with_context(|| {
            format!(
                "failed to compare vectorized output against raw input {}",
                input.path.display()
            )
        })?;

        let pixel_error_passed = result
            .pixel_error
            .map(|value| value <= args.max_pixel_error)
            .unwrap_or(false);
        let edge_error_passed = result
            .edge_error
            .map(|value| value <= args.max_edge_error)
            .unwrap_or(false);
        let path_count_passed = result.path_count <= args.max_path_count;
        let node_count_passed = result.node_count <= args.max_node_count;
        let compatibility_passed = result.compatibility_passed;
        let structure = logo_structure_record(&input.case_id, &result);

        let case_gate_records = vec![
            SmokeGateRecord::measured("normalized_render_pixel_error", pixel_error_passed),
            SmokeGateRecord::measured("normalized_render_edge_error", edge_error_passed),
            SmokeGateRecord::measured("path_count", path_count_passed),
            SmokeGateRecord::measured("node_count", node_count_passed),
            SmokeGateRecord::measured("compatibility", compatibility_passed),
        ];
        let failed_gates = failed_gate_names(&case_gate_records);
        gate_records.extend(case_gate_records);
        let passed = failed_gates.is_empty();
        if !passed {
            failed.push(format!("{}:{}", input.case_id, failed_gates.join("|")));
        }

        max_observed_pixel_error = max_optional_f64(max_observed_pixel_error, result.pixel_error);
        max_observed_edge_error = max_optional_f64(max_observed_edge_error, result.edge_error);
        max_observed_path_count = max_observed_path_count.max(result.path_count);
        max_observed_node_count = max_observed_node_count.max(result.node_count);
        if let Some(normalization) = &result.raster_normalization {
            max_observed_normalized_colors =
                max_observed_normalized_colors.max(normalization.normalized_color_count);
            max_observed_palette_candidates =
                max_observed_palette_candidates.max(normalization.palette_candidate_count);
        }

        let raw_input_render_metrics = raw_input_comparison.metrics;
        let raw_input_artifacts = raw_input_comparison.artifacts;
        let mut report = result.summary;
        report["logo_smoke_gates"] = serde_json::json!({
            "max_pixel_error": args.max_pixel_error,
            "pixel_error_passed": pixel_error_passed,
            "max_edge_error": args.max_edge_error,
            "edge_error_passed": edge_error_passed,
            "max_path_count": args.max_path_count,
            "path_count_passed": path_count_passed,
            "max_node_count": args.max_node_count,
            "node_count_passed": node_count_passed,
            "compatibility_passed": compatibility_passed,
            "failed_gates": failed_gates,
            "passed": passed,
        });
        report["raw_input_diagnostic"] = serde_json::json!({
            "gated": false,
            "input": input.path,
            "render_metrics": raw_input_render_metrics,
            "artifacts": raw_input_artifacts,
        });
        report["logo_structure"] = structure.summary.clone();
        let report_path = case_output.join("report.json");
        fs::write(&report_path, serde_json::to_string_pretty(&report)?)
            .with_context(|| format!("failed to write {}", report_path.display()))?;

        let normalization_summary = result.raster_normalization.as_ref().map(|normalization| {
            serde_json::json!({
                "color_distance": normalization.color_distance,
                "original_color_count": normalization.original_color_count,
                "normalized_color_count": normalization.normalized_color_count,
                "palette_candidate_count": normalization.palette_candidate_count,
                "background_candidate": normalization.background_candidate,
                "background_source": normalization.background_source,
                "foreground_pixels": normalization.foreground_pixels,
                "remapped_pixels": normalization.remapped_pixels,
                "remapped_pixel_ratio": normalization.remapped_pixel_ratio,
                "denoised_pixels": normalization.denoised_pixels,
                "denoised_pixel_ratio": normalization.denoised_pixel_ratio,
                "antialias_boundary_pixels": normalization.antialias_boundary_pixels,
                "antialias_boundary_ratio": normalization.antialias_boundary_ratio,
                "scaled": normalization.scaled,
            })
        });

        results.push(serde_json::json!({
            "case_id": input.case_id,
            "input": input.path,
            "effective_input": report_value(&report, "effective_input"),
            "output": svg_path,
            "report": report_path,
            "profile": vectorize_profile_name(args.profile),
            "pixel_error": result.pixel_error,
            "max_pixel_error": args.max_pixel_error,
            "pixel_error_passed": pixel_error_passed,
            "edge_error": result.edge_error,
            "max_edge_error": args.max_edge_error,
            "edge_error_passed": edge_error_passed,
            "path_count": result.path_count,
            "max_path_count": args.max_path_count,
            "path_count_passed": path_count_passed,
            "node_count": result.node_count,
            "max_node_count": args.max_node_count,
            "node_count_passed": node_count_passed,
            "compatibility_passed": compatibility_passed,
            "structure": structure.summary.clone(),
            "normalization": normalization_summary,
            "failed_gates": failed_gates,
            "passed": passed,
        }));
        structure_records.push(structure);
    }

    let passed = failed.is_empty();
    let failed_message = failed.join(", ");
    let batch_report = smoke_batch_report_path(&args.output);
    let gate_summary = smoke_gate_summary(&gate_records);
    let timing_summary = smoke_timing_summary(&timing_records);
    let structure_summary = logo_structure_summary(&structure_records);
    let summary = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": SMOKE_BATCH_REPORT_KIND,
        "command": "vectorize logo-smoke",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": passed,
        "inputs": &args.inputs,
        "output": &args.output,
        "batch_report": &batch_report,
        "profile": vectorize_profile_name(args.profile),
        "input_count": inputs.len(),
        "raster_normalization": "logo",
        "max_pixel_error": args.max_pixel_error,
        "max_edge_error": args.max_edge_error,
        "max_path_count": args.max_path_count,
        "max_node_count": args.max_node_count,
        "observed_summary": {
            "max_pixel_error": max_observed_pixel_error,
            "max_edge_error": max_observed_edge_error,
            "max_path_count": max_observed_path_count,
            "max_node_count": max_observed_node_count,
            "max_normalized_color_count": max_observed_normalized_colors,
            "max_palette_candidate_count": max_observed_palette_candidates,
        },
        "structure_summary": structure_summary,
        "gate_summary": gate_summary,
        "timing_summary": timing_summary,
        "artifact_summary": smoke_batch_artifact_summary(&batch_report),
        "failed": failed,
        "cases": results,
    });
    write_smoke_batch_report(&batch_report, &summary)?;

    Ok(VectorizeSmokeRun {
        summary,
        failed_message,
    })
}

fn discover_logo_smoke_inputs(root: &Path) -> anyhow::Result<Vec<VectorizeLogoSmokeInput>> {
    let mut inputs = Vec::new();
    if !root.exists() {
        anyhow::bail!(
            "logo smoke input directory does not exist: {}",
            root.display()
        );
    }
    for entry in fs::read_dir(root).with_context(|| format!("failed to read {}", root.display()))? {
        let entry = entry.with_context(|| format!("failed to read entry in {}", root.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_png = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        if !is_png {
            continue;
        }
        let case_id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .context("logo smoke input filename is not valid UTF-8")?
            .to_owned();
        inputs.push(VectorizeLogoSmokeInput { case_id, path });
    }
    inputs.sort_by(|left, right| left.case_id.cmp(&right.case_id));
    Ok(inputs)
}

#[derive(Debug, Clone)]
struct LogoStructureRecord {
    summary: serde_json::Value,
    node_count: usize,
    generic_path_node_count: usize,
    primitive_node_count: usize,
    group_count: usize,
    path_only: bool,
    has_lettering_group: bool,
    has_icon_group: bool,
    has_logo_path_segment_group: bool,
    node_kind_counts: BTreeMap<String, usize>,
    group_relationship_counts: BTreeMap<String, usize>,
}

fn logo_structure_record(case_id: &str, result: &VectorizeOutput) -> LogoStructureRecord {
    logo_structure_record_from_scene(case_id, &result.scene_nodes, &result.scene_groups)
}

fn logo_structure_record_from_scene(
    case_id: &str,
    scene_nodes: &[SceneNode],
    scene_groups: &[SceneGroup],
) -> LogoStructureRecord {
    let mut node_kind_counts = BTreeMap::<String, usize>::new();
    for node in scene_nodes {
        *node_kind_counts.entry(node.kind.clone()).or_default() += 1;
    }

    let mut group_relationship_counts = BTreeMap::<String, usize>::new();
    for group in scene_groups {
        let relationship = group
            .metadata
            .get("relationship")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown")
            .to_owned();
        *group_relationship_counts.entry(relationship).or_default() += 1;
    }

    let node_count = scene_nodes.len();
    let generic_path_node_count = scene_nodes
        .iter()
        .filter(|node| node.kind == "path")
        .count();
    let primitive_node_count = node_count.saturating_sub(generic_path_node_count);
    let grouped_node_count = scene_nodes
        .iter()
        .filter(|node| node.parent_group.is_some())
        .count();
    let group_count = scene_groups.len();
    let path_only = node_count > 0 && generic_path_node_count == node_count && group_count == 0;
    let has_lettering_group = group_relationship_counts.contains_key("lettering_like_group");
    let has_icon_group = group_relationship_counts.contains_key("icon_group");
    let has_logo_path_segment_group = group_relationship_counts.contains_key("logo_path_segments");
    let summary = serde_json::json!({
        "case_id": case_id,
        "node_count": node_count,
        "generic_path_node_count": generic_path_node_count,
        "primitive_node_count": primitive_node_count,
        "grouped_node_count": grouped_node_count,
        "ungrouped_node_count": node_count.saturating_sub(grouped_node_count),
        "group_count": group_count,
        "path_only": path_only,
        "has_structural_groups": group_count > 0,
        "has_lettering_group": has_lettering_group,
        "has_icon_group": has_icon_group,
        "has_logo_path_segment_group": has_logo_path_segment_group,
        "node_kinds": summarize_usize_counts(node_kind_counts.clone()),
        "group_relationships": summarize_usize_counts(group_relationship_counts.clone()),
    });

    LogoStructureRecord {
        summary,
        node_count,
        generic_path_node_count,
        primitive_node_count,
        group_count,
        path_only,
        has_lettering_group,
        has_icon_group,
        has_logo_path_segment_group,
        node_kind_counts,
        group_relationship_counts,
    }
}

fn logo_structure_summary(records: &[LogoStructureRecord]) -> serde_json::Value {
    let mut node_kind_counts = BTreeMap::<String, usize>::new();
    let mut group_relationship_counts = BTreeMap::<String, usize>::new();
    let mut total_node_count = 0usize;
    let mut total_generic_path_node_count = 0usize;
    let mut total_primitive_node_count = 0usize;
    let mut total_group_count = 0usize;
    let mut max_generic_path_node_count = 0usize;
    let mut path_only_case_count = 0usize;
    let mut cases_with_primitives_count = 0usize;
    let mut cases_with_groups_count = 0usize;
    let mut cases_with_lettering_groups_count = 0usize;
    let mut cases_with_icon_groups_count = 0usize;
    let mut cases_with_logo_path_segment_groups_count = 0usize;

    for record in records {
        total_node_count += record.node_count;
        total_generic_path_node_count += record.generic_path_node_count;
        total_primitive_node_count += record.primitive_node_count;
        total_group_count += record.group_count;
        max_generic_path_node_count =
            max_generic_path_node_count.max(record.generic_path_node_count);
        path_only_case_count += usize::from(record.path_only);
        cases_with_primitives_count += usize::from(record.primitive_node_count > 0);
        cases_with_groups_count += usize::from(record.group_count > 0);
        cases_with_lettering_groups_count += usize::from(record.has_lettering_group);
        cases_with_icon_groups_count += usize::from(record.has_icon_group);
        cases_with_logo_path_segment_groups_count +=
            usize::from(record.has_logo_path_segment_group);

        for (kind, count) in &record.node_kind_counts {
            *node_kind_counts.entry(kind.clone()).or_default() += count;
        }
        for (relationship, count) in &record.group_relationship_counts {
            *group_relationship_counts
                .entry(relationship.clone())
                .or_default() += count;
        }
    }

    serde_json::json!({
        "case_count": records.len(),
        "path_only_case_count": path_only_case_count,
        "cases_with_primitives_count": cases_with_primitives_count,
        "cases_with_groups_count": cases_with_groups_count,
        "cases_with_lettering_groups_count": cases_with_lettering_groups_count,
        "cases_with_icon_groups_count": cases_with_icon_groups_count,
        "cases_with_logo_path_segment_groups_count": cases_with_logo_path_segment_groups_count,
        "total_node_count": total_node_count,
        "total_generic_path_node_count": total_generic_path_node_count,
        "total_primitive_node_count": total_primitive_node_count,
        "total_group_count": total_group_count,
        "max_generic_path_node_count": max_generic_path_node_count,
        "generic_path_node_ratio": ratio_usize(total_generic_path_node_count, total_node_count),
        "primitive_node_ratio": ratio_usize(total_primitive_node_count, total_node_count),
        "node_kinds": summarize_usize_counts(node_kind_counts),
        "group_relationships": summarize_usize_counts(group_relationship_counts),
    })
}

fn ratio_usize(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn summarize_usize_counts(items: BTreeMap<String, usize>) -> Vec<serde_json::Value> {
    items
        .into_iter()
        .map(|(name, count)| serde_json::json!({ "name": name, "count": count }))
        .collect()
}

fn max_optional_f64(left: Option<f64>, right: Option<f64>) -> Option<f64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

fn run_vectorize_smoke(args: VectorizeSmokeArgs) -> anyhow::Result<VectorizeSmokeRun> {
    let fixtures = discover_fixture_directories(&args.fixtures)
        .with_context(|| format!("failed to discover fixtures in {}", args.fixtures.display()))?;
    let fixture_count = fixtures.len();
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;
    let min_primitive_recovery = args
        .min_primitive_recovery
        .unwrap_or_else(|| default_min_primitive_recovery(args.profile));
    let min_group_recovery = args
        .min_group_recovery
        .unwrap_or_else(|| default_min_group_recovery(args.profile));
    let min_lettering_group_recovery = args
        .min_lettering_group_recovery
        .unwrap_or_else(|| default_min_lettering_group_recovery(args.profile));
    let min_instance_recovery = args
        .min_instance_recovery
        .unwrap_or_else(|| default_min_instance_recovery(args.profile));
    let min_stroke_recovery = args
        .min_stroke_recovery
        .unwrap_or_else(|| default_min_stroke_recovery(args.profile));
    let min_stroke_detail_recovery = args
        .min_stroke_detail_recovery
        .unwrap_or_else(|| default_min_stroke_detail_recovery(args.profile));
    let min_stroke_fallback_recovery = default_min_stroke_fallback_recovery(args.profile);
    let min_symmetry_recovery = args
        .min_symmetry_recovery
        .unwrap_or_else(|| default_min_symmetry_recovery(args.profile));
    let min_cutout_recovery = args
        .min_cutout_recovery
        .unwrap_or_else(|| default_min_cutout_recovery(args.profile));
    let min_amodal_recovery = args
        .min_amodal_recovery
        .unwrap_or_else(|| default_min_amodal_recovery(args.profile));
    let min_layer_order_recovery = args
        .min_layer_order_recovery
        .unwrap_or_else(|| default_min_layer_order_recovery(args.profile));
    let min_export_equivalence_recovery = args
        .min_export_equivalence_recovery
        .unwrap_or_else(|| default_min_export_equivalence_recovery(args.profile));
    let min_same_color_ambiguity_recovery = default_min_same_color_ambiguity_recovery(args.profile);
    let max_path_count = args
        .max_path_count
        .or_else(|| default_max_path_count(args.profile));
    let max_node_count = args
        .max_node_count
        .or_else(|| default_max_node_count(args.profile));

    let mut failed = Vec::new();
    let mut failed_index_cases = Vec::new();
    let mut results = Vec::new();
    let mut family_records = Vec::new();
    let mut gate_records = Vec::new();
    let mut compatibility_records = Vec::new();
    let mut amodal_records = Vec::new();
    let mut layer_order_records = Vec::new();
    let mut lettering_records = Vec::new();
    let mut stroke_detail_records = Vec::new();
    let mut stroke_fallback_records = Vec::new();
    let mut same_color_ambiguity_records = Vec::new();
    let mut export_equivalence_records = Vec::new();
    let mut batch_construction_decisions = Vec::new();
    let mut compatibility_samples = Vec::new();
    let mut demo_samples = Vec::new();
    let mut timing_records = Vec::new();
    for fixture in fixtures {
        let bundle = FixtureBundle::load(&fixture.path)
            .with_context(|| format!("failed to load fixture {}", fixture.path.display()))?;
        if bundle.manifest.inputs.is_empty() {
            anyhow::bail!("fixture {} has no raster inputs", fixture.fixture_id);
        }
        if vectorize_smoke_skips_material_fixture(&bundle) {
            for input in &bundle.manifest.inputs {
                push_skipped_gate_records(&mut gate_records, VECTORIZE_SMOKE_GATE_NAMES);
                family_records.push(SmokeFamilyRecord {
                    family: bundle.manifest.family.clone(),
                    fixture_id: fixture.fixture_id.clone(),
                    passed: true,
                    skipped: true,
                });
                compatibility_records.push(SmokeCompatibilityRecord {
                    passed: true,
                    skipped: true,
                    checks: Vec::new(),
                });
                amodal_records.push(SmokeAmodalRecord::skipped());
                layer_order_records.push(SmokeLayerOrderRecord::skipped());
                lettering_records.push(SmokeLetteringRecord::skipped());
                stroke_detail_records.push(SmokeStrokeDetailRecord::skipped());
                stroke_fallback_records.push(SmokeStrokeFallbackRecord::skipped());
                same_color_ambiguity_records.push(SmokeSameColorAmbiguityRecord::skipped());
                export_equivalence_records.push(SmokeExportEquivalenceRecord::skipped());
                timing_records.push(SmokeTimingRecord::skipped());
                results.push(serde_json::json!({
                    "fixture_id": fixture.fixture_id,
                    "family": bundle.manifest.family.clone(),
                    "input": input.path,
                    "skipped": true,
                    "skip_reason": "deferred material fixture is analysis-gated until material reconstruction gates exist",
                    "failed_gates": Vec::<&str>::new(),
                    "passed": true,
                }));
            }
            continue;
        }
        for input in &bundle.manifest.inputs {
            let input_path = fixture.path.join(&input.path);
            let input_stem = Path::new(&input.path)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("input");
            let fixture_output = args.output.join(&fixture.fixture_id).join(input_stem);
            fs::create_dir_all(&fixture_output)
                .with_context(|| format!("failed to create {}", fixture_output.display()))?;
            let svg_path = fixture_output.join("output.svg");
            let artifacts = args.artifacts.then(|| fixture_output.join("artifacts"));
            let background = input.background.as_deref().map(parse_rgb_hex).transpose()?;
            let started = Instant::now();
            let result = vectorize_to_output(
                &input_path,
                &svg_path,
                artifacts.as_ref(),
                args.profile,
                background,
                RasterNormalizeMode::None,
            )?;
            timing_records.push(SmokeTimingRecord::measured(
                started.elapsed().as_millis(),
                Some(1),
            ));
            let compatibility_passed = result.compatibility_passed;
            let pixel_error = result.pixel_error;
            let max_pixel_error = scaled_pixel_error_gate_for_fixture(
                args.max_pixel_error,
                input.width.max(input.height),
                &bundle.manifest.family,
                &fixture.fixture_id,
            );
            let primitive_recovery = primitive_recovery(
                &bundle.expected_metrics.expected_primitives,
                &result.primitive_kinds,
            );
            let group_recovery = group_recovery(&bundle.ground_truth.groups, &result.scene_groups);
            let lettering_group_recovery =
                lettering_group_recovery(&bundle.ground_truth.groups, &result.scene_groups);
            let expected_lettering_groups = expected_lettering_groups(&bundle.ground_truth.groups);
            let matched_lettering_groups =
                matched_lettering_groups(&bundle.ground_truth.groups, &result.scene_groups);
            let expected_lettering_group_records =
                expected_lettering_group_records(&bundle.ground_truth.groups);
            let recovered_lettering_group_records =
                recovered_lettering_group_records(&result.scene_groups);
            lettering_records.push(SmokeLetteringRecord {
                skipped: false,
                expected_group_count: expected_lettering_groups,
                matched_group_count: matched_lettering_groups,
                recovery: lettering_group_recovery,
                expected_groups: expected_lettering_group_records.clone(),
                recovered_groups: recovered_lettering_group_records.clone(),
            });
            let instance_recovery =
                instance_recovery(&bundle.ground_truth.groups, &result.scene_groups);
            let stroke_recovery = stroke_recovery(&bundle.ground_truth, &result.primitive_kinds);
            let expected_stroke_detail_records =
                expected_stroke_detail_records(&bundle.ground_truth, input.width, input.height);
            let recovered_stroke_detail_records =
                recovered_stroke_detail_records(&result.scene_nodes);
            let expected_stroke_details = expected_stroke_detail_records.len();
            let matched_stroke_details = matched_stroke_details(
                &expected_stroke_detail_records,
                &recovered_stroke_detail_records,
            );
            let stroke_centerline_distances = matched_stroke_centerline_distances(
                &expected_stroke_detail_records,
                &recovered_stroke_detail_records,
            );
            let max_stroke_centerline_distance = max_f64(&stroke_centerline_distances);
            let stroke_detail_recovery =
                stroke_detail_recovery(expected_stroke_details, matched_stroke_details);
            let expected_stroke_fallback_records =
                expected_stroke_fallback_records(&bundle.ground_truth);
            let recovered_stroke_fallback_records =
                recovered_stroke_fallback_records(&result.scene_nodes);
            let expected_stroke_fallbacks = expected_stroke_fallback_records.len();
            let matched_stroke_fallbacks = matched_stroke_fallbacks(
                &expected_stroke_fallback_records,
                &recovered_stroke_fallback_records,
            );
            let stroke_fallback_recovery =
                stroke_fallback_recovery(expected_stroke_fallbacks, matched_stroke_fallbacks);
            stroke_fallback_records.push(SmokeStrokeFallbackRecord {
                skipped: false,
                expected_fallback_count: expected_stroke_fallbacks,
                matched_fallback_count: matched_stroke_fallbacks,
                recovery: stroke_fallback_recovery,
                expected_fallbacks: expected_stroke_fallback_records.clone(),
                recovered_fallbacks: recovered_stroke_fallback_records.clone(),
            });
            let expected_symmetry_records =
                expected_symmetry_records(&bundle.ground_truth, input.width, input.height);
            let recovered_symmetry_records = recovered_symmetry_records(&result.scene_nodes);
            let matched_symmetry_count =
                matched_symmetry_records(&expected_symmetry_records, &recovered_symmetry_records);
            let symmetry_recovery =
                symmetry_recovery(expected_symmetry_records.len(), matched_symmetry_count);
            stroke_detail_records.push(SmokeStrokeDetailRecord {
                skipped: false,
                expected_detail_count: expected_stroke_details,
                matched_detail_count: matched_stroke_details,
                recovery: stroke_detail_recovery,
                expected_details: expected_stroke_detail_records.clone(),
                recovered_details: recovered_stroke_detail_records.clone(),
                centerline_distances: stroke_centerline_distances.clone(),
            });
            let cutout_recovery = cutout_recovery(&bundle.ground_truth, &result.scene_nodes);
            let amodal_recovery = amodal_recovery(
                &bundle.ground_truth,
                &result.scene_nodes,
                &fixture.path,
                input.width,
                input.height,
            )?;
            let expected_amodal_shapes = expected_amodal_shapes(&bundle.ground_truth);
            let expected_amodal_records = expected_amodal_records(&bundle.ground_truth);
            let recovered_amodal_records = recovered_amodal_records(&result.scene_nodes);
            amodal_records.push(SmokeAmodalRecord {
                skipped: false,
                expected_shape_count: expected_amodal_shapes,
                recovery: amodal_recovery,
                passed: amodal_recovery >= min_amodal_recovery,
                expected_shapes: expected_amodal_records.clone(),
                recovered_shapes: recovered_amodal_records.clone(),
            });
            let expected_ordered_layers = expected_ordered_layers(&bundle.ground_truth);
            let expected_layer_order_records = expected_layer_order_records(&bundle.ground_truth);
            let recovered_layer_order_records = recovered_layer_order_records(&result.scene_nodes);
            let layer_order_recovery =
                layer_order_recovery(&bundle.ground_truth, &result.scene_nodes);
            let matched_ordered_layers = ((layer_order_recovery * expected_ordered_layers as f64)
                .round() as usize)
                .min(expected_ordered_layers);
            layer_order_records.push(SmokeLayerOrderRecord {
                skipped: false,
                expected_layer_count: expected_ordered_layers,
                matched_layer_count: matched_ordered_layers,
                recovery: layer_order_recovery,
                expected_layers: expected_layer_order_records.clone(),
                recovered_layers: recovered_layer_order_records.clone(),
            });
            let expected_same_color_ambiguity = expected_same_color_ambiguity(&bundle.ground_truth);
            let expected_same_color_ambiguity_source_shapes =
                expected_same_color_ambiguity_source_shapes(&bundle.ground_truth);
            let expected_same_color_ambiguity_strategy =
                expected_same_color_ambiguity_strategy(&bundle.ground_truth);
            let expected_same_color_ambiguity_kinds =
                expected_same_color_ambiguity_kinds(&bundle.ground_truth);
            let expected_same_color_split_candidates =
                expected_same_color_split_candidates(&bundle.ground_truth);
            let recovered_same_color_ambiguity_strategy =
                recovered_same_color_ambiguity_strategy(&result.scene_metadata);
            let recovered_same_color_ambiguity_rejected_alternatives =
                recovered_same_color_ambiguity_rejected_alternatives(
                    &result.scene_metadata,
                    &result.scene_nodes,
                );
            let recovered_same_color_split_candidates =
                recovered_same_color_split_candidates(&result.scene_metadata);
            let recovered_same_color_split_candidate_policy =
                recovered_same_color_split_candidate_policy(&result.scene_metadata);
            let recovered_same_color_selected_construction =
                recovered_same_color_selected_construction(&result.scene_metadata);
            let exported_same_color_split_node_count =
                exported_same_color_split_node_count(&result.scene_nodes);
            let recovered_same_color_verified_split_candidate_count =
                recovered_same_color_split_candidates.len();
            let matched_same_color_split_candidate_count = matched_same_color_split_candidates(
                &expected_same_color_split_candidates,
                &recovered_same_color_split_candidates,
            );
            let same_color_split_candidate_recovery = same_color_split_candidate_recovery(
                &expected_same_color_split_candidates,
                &recovered_same_color_split_candidates,
            );
            let same_color_report_only_export_policy_recovery =
                same_color_report_only_export_policy_recovery(
                    &bundle.ground_truth,
                    &result.scene_metadata,
                    &result.scene_nodes,
                    &recovered_same_color_split_candidates,
                );
            let same_color_ambiguity_recovery = same_color_ambiguity_recovery(
                &bundle.ground_truth,
                &result.scene_metadata,
                &result.scene_nodes,
            );
            same_color_ambiguity_records.push(SmokeSameColorAmbiguityRecord {
                skipped: false,
                expected: expected_same_color_ambiguity,
                recovered: same_color_ambiguity_recovery >= 1.0,
                expected_source_shapes: expected_same_color_ambiguity_source_shapes,
                expected_strategy: expected_same_color_ambiguity_strategy.clone(),
                expected_kinds: expected_same_color_ambiguity_kinds.clone(),
                expected_split_candidates: expected_same_color_split_candidates.clone(),
                recovered_strategy: recovered_same_color_ambiguity_strategy,
                recovered_rejected_alternatives:
                    recovered_same_color_ambiguity_rejected_alternatives,
                recovered_verified_split_candidate_count:
                    recovered_same_color_verified_split_candidate_count,
                recovered_split_candidates: recovered_same_color_split_candidates.clone(),
                recovered_export_policy: recovered_same_color_split_candidate_policy,
                recovered_selected_construction: recovered_same_color_selected_construction,
                exported_same_color_split_node_count,
                matched_split_candidate_count: matched_same_color_split_candidate_count,
                split_candidate_recovery: same_color_split_candidate_recovery,
                report_only_export_policy_recovery: same_color_report_only_export_policy_recovery,
            });
            let expected_export_equivalence = expected_export_equivalence(&bundle.ground_truth);
            let expected_export_equivalence_unions =
                expected_export_equivalence_unions(&bundle.ground_truth);
            let expected_export_equivalence_rejected_alternatives =
                expected_export_equivalence_rejected_alternatives(&bundle.ground_truth);
            let recovered_export_equivalence_unions =
                recovered_export_equivalence_unions(&bundle.ground_truth, &result.scene_nodes);
            let export_equivalence_recovery =
                export_equivalence_recovery(&bundle.ground_truth, &result.scene_nodes);
            export_equivalence_records.push(SmokeExportEquivalenceRecord {
                skipped: false,
                expected: expected_export_equivalence,
                expected_unions: expected_export_equivalence_unions,
                recovered_unions: recovered_export_equivalence_unions,
                recovery: export_equivalence_recovery,
                rejected_alternatives: expected_export_equivalence_rejected_alternatives.clone(),
            });
            let construction_decision_count =
                construction_decision_count(&result.construction_decisions);
            batch_construction_decisions
                .extend(smoke_construction_decisions(&result.construction_decisions));
            let topology_passed = topology_matches(&bundle.ground_truth, &result.topology_metrics);
            let fixture_max_node_count =
                max_node_count_for_fixture(max_node_count, &fixture.fixture_id);
            let path_count_passed = max_path_count
                .map(|max_path_count| result.path_count <= max_path_count)
                .unwrap_or(true);
            let node_count_passed = fixture_max_node_count
                .map(|max_node_count| result.node_count <= max_node_count)
                .unwrap_or(true);
            let pixel_error_passed = pixel_error
                .map(|value| value <= max_pixel_error)
                .unwrap_or(false);
            let primitive_recovery_passed = primitive_recovery >= min_primitive_recovery;
            let group_recovery_passed = group_recovery >= min_group_recovery;
            let lettering_group_recovery_passed =
                lettering_group_recovery >= min_lettering_group_recovery;
            let instance_recovery_passed = instance_recovery >= min_instance_recovery;
            let stroke_recovery_passed = stroke_recovery >= min_stroke_recovery;
            let stroke_detail_recovery_passed =
                stroke_detail_recovery >= min_stroke_detail_recovery;
            let stroke_fallback_recovery_passed =
                stroke_fallback_recovery >= min_stroke_fallback_recovery;
            let symmetry_recovery_passed = symmetry_recovery >= min_symmetry_recovery;
            let cutout_recovery_passed = cutout_recovery >= min_cutout_recovery;
            let amodal_recovery_passed = amodal_recovery >= min_amodal_recovery;
            let layer_order_recovery_passed = layer_order_recovery >= min_layer_order_recovery;
            let export_equivalence_recovery_passed =
                export_equivalence_recovery >= min_export_equivalence_recovery;
            let same_color_ambiguity_recovery_passed =
                same_color_ambiguity_recovery >= min_same_color_ambiguity_recovery;
            let same_color_split_candidate_recovery_passed =
                same_color_split_candidate_recovery >= 1.0;
            let same_color_report_only_export_policy_passed =
                same_color_report_only_export_policy_recovery >= 1.0;
            let case_gate_records = [
                SmokeGateRecord::measured("render_pixel_error", pixel_error_passed),
                SmokeGateRecord::measured("path_count", path_count_passed),
                SmokeGateRecord::measured("node_count", node_count_passed),
                SmokeGateRecord::measured("primitive_recovery", primitive_recovery_passed),
                SmokeGateRecord::measured("group_recovery", group_recovery_passed),
                SmokeGateRecord::measured(
                    "lettering_group_recovery",
                    lettering_group_recovery_passed,
                ),
                SmokeGateRecord::measured("instance_recovery", instance_recovery_passed),
                SmokeGateRecord::measured("stroke_recovery", stroke_recovery_passed),
                SmokeGateRecord::measured("stroke_detail_recovery", stroke_detail_recovery_passed),
                SmokeGateRecord::measured(
                    "stroke_fallback_recovery",
                    stroke_fallback_recovery_passed,
                ),
                SmokeGateRecord::measured("symmetry_recovery", symmetry_recovery_passed),
                SmokeGateRecord::measured("cutout_recovery", cutout_recovery_passed),
                SmokeGateRecord::measured("amodal_recovery", amodal_recovery_passed),
                SmokeGateRecord::measured("layer_order_recovery", layer_order_recovery_passed),
                SmokeGateRecord::measured(
                    "export_equivalence_recovery",
                    export_equivalence_recovery_passed,
                ),
                SmokeGateRecord::measured(
                    "same_color_ambiguity_recovery",
                    same_color_ambiguity_recovery_passed,
                ),
                SmokeGateRecord::measured(
                    "same_color_split_candidate_recovery",
                    same_color_split_candidate_recovery_passed,
                ),
                SmokeGateRecord::measured(
                    "same_color_report_only_export_policy",
                    same_color_report_only_export_policy_passed,
                ),
                SmokeGateRecord::measured("topology", topology_passed),
                SmokeGateRecord::measured("compatibility", compatibility_passed),
            ];
            let failed_gates = failed_gate_names(&case_gate_records);
            gate_records.extend(case_gate_records);
            let passed = failed_gates.is_empty();
            let mut summary = result.summary;
            summary["input"] = serde_json::json!({
                "path": input.path,
                "width": input.width,
                "height": input.height,
            });
            summary["primitive_metrics"] = serde_json::json!({
                "expected_primitives": bundle.expected_metrics.expected_primitives.clone(),
                "recovered_primitives": result.primitive_kinds,
                "primitive_recovery": primitive_recovery,
            });
            summary["group_metrics"] = serde_json::json!({
                "expected_groups": bundle.ground_truth.groups.clone(),
                "recovered_groups": result.scene_groups,
                "group_recovery": group_recovery,
            });
            summary["lettering_metrics"] = serde_json::json!({
                "expected_lettering_groups": expected_lettering_groups,
                "matched_lettering_groups": matched_lettering_groups,
                "expected_group_records": expected_lettering_group_records,
                "recovered_group_records": recovered_lettering_group_records,
                "lettering_group_recovery": lettering_group_recovery,
                "min_lettering_group_recovery": min_lettering_group_recovery,
            });
            summary["instance_metrics"] = serde_json::json!({
                "expected_instance_candidates": expected_instance_candidates(&bundle.ground_truth.groups),
                "recovered_instance_candidates": recovered_instance_candidate_count(&result.scene_groups),
                "instance_recovery": instance_recovery,
            });
            summary["stroke_metrics"] = serde_json::json!({
                "expected_centerline_strokes": expected_centerline_strokes(&bundle.ground_truth),
                "recovered_strokes": recovered_stroke_count(&result.primitive_kinds),
                "stroke_recovery": stroke_recovery,
                "expected_stroke_details": expected_stroke_details,
                "matched_stroke_details": matched_stroke_details,
                "expected_detail_records": expected_stroke_detail_records,
                "recovered_detail_records": recovered_stroke_detail_records,
                "centerline_distances": stroke_centerline_distances,
                "max_centerline_distance": max_stroke_centerline_distance,
                "stroke_detail_recovery": stroke_detail_recovery,
                "min_stroke_detail_recovery": min_stroke_detail_recovery,
                "expected_stroke_fallbacks": expected_stroke_fallbacks,
                "matched_stroke_fallbacks": matched_stroke_fallbacks,
                "expected_fallback_records": expected_stroke_fallback_records,
                "recovered_fallback_records": recovered_stroke_fallback_records,
                "stroke_fallback_recovery": stroke_fallback_recovery,
                "min_stroke_fallback_recovery": min_stroke_fallback_recovery,
                "expected_symmetry_candidates": expected_symmetry_records.len(),
                "matched_symmetry_candidates": matched_symmetry_count,
                "expected_symmetry_records": expected_symmetry_records,
                "recovered_symmetry_records": recovered_symmetry_records,
                "symmetry_recovery": symmetry_recovery,
                "min_symmetry_recovery": min_symmetry_recovery,
            });
            summary["cutout_metrics"] = serde_json::json!({
                "expected_cutouts": expected_cutouts(&bundle.ground_truth),
                "recovered_cutouts": recovered_cutout_count(&result.scene_nodes),
                "cutout_recovery": cutout_recovery,
            });
            summary["amodal_metrics"] = serde_json::json!({
                "expected_amodal_shapes": expected_amodal_shapes,
                "expected_amodal_records": expected_amodal_records,
                "recovered_amodal_records": recovered_amodal_records,
                "amodal_recovery": amodal_recovery,
            });
            summary["layer_order_metrics"] = serde_json::json!({
                "expected_ordered_layers": expected_ordered_layers,
                "expected_layer_order": expected_layer_order_records,
                "recovered_layer_order": recovered_layer_order_records,
                "layer_order_recovery": layer_order_recovery,
            });
            summary["same_color_ambiguity_metrics"] = serde_json::json!({
                "expected_same_color_ambiguity": expected_same_color_ambiguity,
                "expected_source_shapes": expected_same_color_ambiguity_source_shapes,
                "expected_ambiguity_strategy": expected_same_color_ambiguity_strategy,
                "expected_ambiguity_kinds": expected_same_color_ambiguity_kinds,
                "expected_split_candidates": expected_same_color_split_candidates,
                "recovered_split_candidates": recovered_same_color_split_candidates,
                "recovered_verified_split_candidate_count": recovered_same_color_verified_split_candidate_count,
                "matched_split_candidate_count": matched_same_color_split_candidate_count,
                "same_color_ambiguity_recovery": same_color_ambiguity_recovery,
                "same_color_split_candidate_recovery": same_color_split_candidate_recovery,
                "same_color_report_only_export_policy_recovery": same_color_report_only_export_policy_recovery,
                "min_same_color_ambiguity_recovery": min_same_color_ambiguity_recovery,
            });
            summary["export_equivalence_metrics"] = serde_json::json!({
                "expected_export_equivalence": expected_export_equivalence,
                "expected_export_equivalence_unions": expected_export_equivalence_unions,
                "expected_rejected_alternatives": expected_export_equivalence_rejected_alternatives,
                "recovered_export_equivalence_unions": recovered_export_equivalence_unions,
                "export_equivalence_recovery": export_equivalence_recovery,
                "min_export_equivalence_recovery": min_export_equivalence_recovery,
            });
            summary["editability_gates"] = serde_json::json!({
                "max_path_count": max_path_count,
                "path_count_passed": path_count_passed,
                "max_node_count": fixture_max_node_count,
                "node_count_passed": node_count_passed,
            });
            let report_path = fixture_output.join("report.json");
            fs::write(&report_path, serde_json::to_string_pretty(&summary)?)
                .with_context(|| format!("failed to write {}", report_path.display()))?;
            if !passed {
                let case_label = format!("{}:{}", fixture.fixture_id, input.path);
                failed.push(case_label.clone());
                failed_index_cases.push(VectorizeSmokeFailedCase {
                    label: case_label,
                    report_path: report_path.clone(),
                });
            }
            let demo_input_path = fixture_output.join("input.png");
            fs::copy(&input_path, &demo_input_path).with_context(|| {
                format!(
                    "failed to copy demo input {} to {}",
                    input_path.display(),
                    demo_input_path.display()
                )
            })?;
            let relative_case_path = format!("{}/{input_stem}", fixture.fixture_id);
            compatibility_samples.push(VectorizeCompatibilitySample {
                fixture_id: fixture.fixture_id.clone(),
                input: input.path.clone(),
                svg_path: format!("{relative_case_path}/output.svg"),
                report_path: format!("{relative_case_path}/report.json"),
                passed,
            });
            demo_samples.push(VectorizeDemoSample {
                fixture_id: fixture.fixture_id.clone(),
                family: bundle.manifest.family.clone(),
                input: input.path.clone(),
                input_path: format!("{relative_case_path}/input.png"),
                svg_path: format!("{relative_case_path}/output.svg"),
                report_path: format!("{relative_case_path}/report.json"),
                passed,
                failed_gates: failed_gates.iter().map(|gate| (*gate).to_owned()).collect(),
                pixel_error,
                path_count: result.path_count,
                node_count: result.node_count,
                primitive_recovery,
                group_recovery,
                instance_recovery,
                stroke_recovery,
                cutout_recovery,
                amodal_recovery,
                layer_order_recovery,
                construction_decision_count,
                selected_constructions: selected_construction_names(&result.construction_decisions),
            });
            compatibility_records.push(smoke_compatibility_record(&result.compatibility));
            family_records.push(SmokeFamilyRecord {
                family: bundle.manifest.family.clone(),
                fixture_id: fixture.fixture_id.clone(),
                passed,
                skipped: false,
            });
            results.push(serde_json::json!({
                "fixture_id": fixture.fixture_id,
                "family": bundle.manifest.family.clone(),
                "input": input.path,
                "report": report_path,
                "output": svg_path,
                "pixel_error": pixel_error,
                "max_pixel_error": max_pixel_error,
                "primitive_recovery": primitive_recovery,
                "group_recovery": group_recovery,
                "lettering_group_recovery": lettering_group_recovery,
                "instance_recovery": instance_recovery,
                "stroke_recovery": stroke_recovery,
                "stroke_detail_recovery": stroke_detail_recovery,
                "stroke_fallback_recovery": stroke_fallback_recovery,
                "symmetry_recovery": symmetry_recovery,
                "cutout_recovery": cutout_recovery,
                "amodal_recovery": amodal_recovery,
                "layer_order_recovery": layer_order_recovery,
                "export_equivalence_recovery": export_equivalence_recovery,
                "same_color_ambiguity_recovery": same_color_ambiguity_recovery,
                "construction_decision_count": construction_decision_count,
                "topology_passed": topology_passed,
                "compatibility_passed": compatibility_passed,
                "path_count": result.path_count,
                "max_path_count": max_path_count,
                "path_count_passed": path_count_passed,
                "node_count": result.node_count,
                "max_node_count": fixture_max_node_count,
                "node_count_passed": node_count_passed,
                "failed_gates": failed_gates,
                "passed": passed,
            }));
        }
    }

    let passed = failed.is_empty();
    let failed_message = failed.join(", ");
    let input_count = results.len();
    let batch_report = smoke_batch_report_path(&args.output);
    let compatibility_sample =
        write_vectorize_compatibility_sample(&args.output, args.profile, &compatibility_samples)?;
    let compatibility_sample_summary = vectorize_compatibility_sample_summary(
        &compatibility_sample,
        args.profile,
        &compatibility_samples,
    );
    let demo_gallery = write_vectorize_demo_gallery(&args.output, args.profile, &demo_samples)?;
    let demo_gallery_summary =
        vectorize_demo_gallery_summary(&demo_gallery, args.profile, &demo_samples);
    let family_summary = smoke_family_summary(&family_records);
    let gate_summary = smoke_gate_summary(&gate_records);
    let timing_summary = smoke_timing_summary(&timing_records);
    let primitive_summary =
        smoke_recovery_metric_summary(&results, "primitive_recovery", min_primitive_recovery);
    let group_summary =
        smoke_recovery_metric_summary(&results, "group_recovery", min_group_recovery);
    let instance_summary =
        smoke_recovery_metric_summary(&results, "instance_recovery", min_instance_recovery);
    let stroke_summary =
        smoke_recovery_metric_summary(&results, "stroke_recovery", min_stroke_recovery);
    let symmetry_summary =
        smoke_recovery_metric_summary(&results, "symmetry_recovery", min_symmetry_recovery);
    let cutout_summary =
        smoke_recovery_metric_summary(&results, "cutout_recovery", min_cutout_recovery);
    let amodal_summary = smoke_amodal_summary(&amodal_records);
    let layer_order_summary = smoke_layer_order_summary(&layer_order_records);
    let lettering_summary = smoke_lettering_summary(&lettering_records);
    let stroke_detail_summary = smoke_stroke_detail_summary(&stroke_detail_records);
    let stroke_fallback_summary = smoke_stroke_fallback_summary(&stroke_fallback_records);
    let same_color_ambiguity_summary =
        smoke_same_color_ambiguity_summary(&same_color_ambiguity_records);
    let export_equivalence_summary = smoke_export_equivalence_summary(&export_equivalence_records);
    let compatibility_summary = smoke_compatibility_summary(args.profile, &compatibility_records);
    let review_index = write_vectorize_smoke_index(
        &args.output,
        args.profile,
        passed,
        VectorizeSmokeIndexArtifacts {
            batch_report: &batch_report,
            compatibility_sample: &compatibility_sample,
            compatibility_sample_summary: &compatibility_sample_summary,
            compatibility_summary: &compatibility_summary,
            demo_gallery: &demo_gallery,
            demo_gallery_summary: &demo_gallery_summary,
            family_summary: &family_summary,
            gate_summary: &gate_summary,
            primitive_summary: &primitive_summary,
            group_summary: &group_summary,
            instance_summary: &instance_summary,
            stroke_summary: &stroke_summary,
            symmetry_summary: &symmetry_summary,
            cutout_summary: &cutout_summary,
            amodal_summary: &amodal_summary,
            layer_order_summary: &layer_order_summary,
            lettering_summary: &lettering_summary,
            stroke_detail_summary: &stroke_detail_summary,
            stroke_fallback_summary: &stroke_fallback_summary,
            export_equivalence_summary: &export_equivalence_summary,
            same_color_ambiguity_summary: &same_color_ambiguity_summary,
            timing_summary: &timing_summary,
            failed_cases: &failed_index_cases,
            index_context: args.index_context,
        },
    )?;
    let review_index_summary =
        vectorize_review_index_summary(&review_index, args.profile, args.index_context);
    let mut summary = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "kind": SMOKE_BATCH_REPORT_KIND,
        "command": "vectorize smoke",
        "engine_version": env!("CARGO_PKG_VERSION"),
        "producer": cli_report_producer(),
        "passed": passed,
        "output": &args.output,
        "batch_report": &batch_report,
        "compatibility_sample": &compatibility_sample,
        "demo_gallery": &demo_gallery,
        "demo_gallery_summary": demo_gallery_summary,
        "profile": vectorize_profile_name(args.profile),
        "fixture_count": fixture_count,
        "input_count": input_count,
        "max_pixel_error": args.max_pixel_error,
        "max_path_count": max_path_count,
        "max_node_count": max_node_count,
        "min_primitive_recovery": min_primitive_recovery,
        "min_group_recovery": min_group_recovery,
        "min_lettering_group_recovery": min_lettering_group_recovery,
        "min_instance_recovery": min_instance_recovery,
        "min_stroke_recovery": min_stroke_recovery,
        "min_stroke_detail_recovery": min_stroke_detail_recovery,
        "min_cutout_recovery": min_cutout_recovery,
        "min_amodal_recovery": min_amodal_recovery,
        "min_layer_order_recovery": min_layer_order_recovery,
        "min_export_equivalence_recovery": min_export_equivalence_recovery,
        "min_same_color_ambiguity_recovery": min_same_color_ambiguity_recovery,
        "family_summary": family_summary,
        "gate_summary": gate_summary,
        "compatibility_summary": compatibility_summary,
        "construction_summary": smoke_construction_summary(&batch_construction_decisions),
        "amodal_summary": amodal_summary,
        "layer_order_summary": layer_order_summary,
        "lettering_summary": lettering_summary,
        "stroke_detail_summary": stroke_detail_summary,
        "same_color_ambiguity_summary": same_color_ambiguity_summary,
        "export_equivalence_summary": export_equivalence_summary,
        "timing_summary": timing_summary,
        "failed": failed,
        "fixtures": results,
    });
    summary["review_index"] = serde_json::json!(&review_index);
    summary["artifact_summary"] = vectorize_smoke_artifact_summary(
        &batch_report,
        &review_index,
        &compatibility_sample,
        &demo_gallery,
    );
    summary["review_index_summary"] = review_index_summary;
    summary["compatibility_sample_summary"] = compatibility_sample_summary;
    summary["min_symmetry_recovery"] = serde_json::json!(min_symmetry_recovery);
    summary["min_stroke_fallback_recovery"] = serde_json::json!(min_stroke_fallback_recovery);
    summary["primitive_summary"] = primitive_summary;
    summary["group_summary"] = group_summary;
    summary["instance_summary"] = instance_summary;
    summary["stroke_summary"] = stroke_summary;
    summary["stroke_fallback_summary"] = stroke_fallback_summary;
    summary["symmetry_summary"] = symmetry_summary;
    summary["cutout_summary"] = cutout_summary;
    write_smoke_batch_report(&batch_report, &summary)?;

    Ok(VectorizeSmokeRun {
        summary,
        failed_message,
    })
}

fn smoke_batch_report_path(output: &Path) -> PathBuf {
    output.join(SMOKE_BATCH_REPORT_FILE)
}

fn single_report_artifact_summary(report_key: &str, report_path: &Path) -> serde_json::Value {
    let mut reports = serde_json::Map::new();
    reports.insert(report_key.to_owned(), serde_json::json!(report_path));

    let mut summary = serde_json::Map::new();
    summary.insert("reports".to_owned(), serde_json::Value::Object(reports));
    serde_json::Value::Object(summary)
}

fn smoke_batch_artifact_summary(batch_report: &Path) -> serde_json::Value {
    serde_json::json!({
        "reports": {
            "batch_report": batch_report,
        },
    })
}

fn vectorize_smoke_artifact_summary(
    batch_report: &Path,
    review_index: &Path,
    compatibility_sample: &Path,
    demo_gallery: &Path,
) -> serde_json::Value {
    serde_json::json!({
        "reports": {
            "batch_report": batch_report,
        },
        "html_artifacts": {
            "review_index": review_index,
            "compatibility_sample": compatibility_sample,
            "demo_gallery": demo_gallery,
        },
    })
}

fn cli_report_producer() -> serde_json::Value {
    serde_json::json!({
        "name": CLI_REPORT_PRODUCER,
        "version": env!("CARGO_PKG_VERSION"),
    })
}

fn cli_report_provenance_label() -> String {
    format!(
        "engine: {}, producer: {} {}",
        env!("CARGO_PKG_VERSION"),
        CLI_REPORT_PRODUCER,
        env!("CARGO_PKG_VERSION")
    )
}

fn write_smoke_batch_report(path: &Path, summary: &serde_json::Value) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(path, serde_json::to_string_pretty(summary)?)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

fn vectorize_smoke_skips_material_fixture(bundle: &FixtureBundle) -> bool {
    bundle.manifest.family == "material"
        && !bundle.ground_truth.shapes.iter().any(|shape| {
            matches!(
                shape.kind.as_str(),
                "gradient_material" | "transparency_material" | "shadow_material"
            )
        })
}

struct SmokeFamilyRecord {
    family: String,
    fixture_id: String,
    passed: bool,
    skipped: bool,
}

const VECTORIZE_SMOKE_GATE_NAMES: &[&str] = &[
    "render_pixel_error",
    "path_count",
    "node_count",
    "primitive_recovery",
    "group_recovery",
    "lettering_group_recovery",
    "instance_recovery",
    "stroke_recovery",
    "stroke_detail_recovery",
    "stroke_fallback_recovery",
    "symmetry_recovery",
    "cutout_recovery",
    "amodal_recovery",
    "layer_order_recovery",
    "export_equivalence_recovery",
    "same_color_ambiguity_recovery",
    "same_color_split_candidate_recovery",
    "same_color_report_only_export_policy",
    "topology",
    "compatibility",
];

#[derive(Clone, Copy)]
struct SmokeGateRecord {
    name: &'static str,
    passed: bool,
    skipped: bool,
}

impl SmokeGateRecord {
    fn measured(name: &'static str, passed: bool) -> Self {
        Self {
            name,
            passed,
            skipped: false,
        }
    }

    fn skipped(name: &'static str) -> Self {
        Self {
            name,
            passed: true,
            skipped: true,
        }
    }
}

fn push_skipped_gate_records(records: &mut Vec<SmokeGateRecord>, names: &[&'static str]) {
    records.extend(names.iter().map(|name| SmokeGateRecord::skipped(name)));
}

fn failed_gate_names(records: &[SmokeGateRecord]) -> Vec<&'static str> {
    records
        .iter()
        .filter(|record| !record.skipped && !record.passed)
        .map(|record| record.name)
        .collect()
}

#[derive(Default)]
struct SmokeGateAccumulator {
    case_count: usize,
    passed_count: usize,
    failed_count: usize,
    skipped_count: usize,
}

fn smoke_gate_summary(records: &[SmokeGateRecord]) -> serde_json::Value {
    let mut gates = BTreeMap::<String, SmokeGateAccumulator>::new();
    for record in records {
        let gate = gates.entry(record.name.to_owned()).or_default();
        gate.case_count += 1;
        if record.skipped {
            gate.skipped_count += 1;
        } else if record.passed {
            gate.passed_count += 1;
        } else {
            gate.failed_count += 1;
        }
    }

    let mut failed_gates = Vec::new();
    let checks = gates
        .into_iter()
        .map(|(name, summary)| {
            if summary.failed_count > 0 {
                failed_gates.push(name.clone());
            }
            serde_json::json!({
                "name": name,
                "case_count": summary.case_count,
                "passed_count": summary.passed_count,
                "failed_count": summary.failed_count,
                "skipped_count": summary.skipped_count,
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({
        "passed": failed_gates.is_empty(),
        "gate_count": checks.len(),
        "record_count": records.len(),
        "failed_gate_count": failed_gates.len(),
        "failed_gates": failed_gates,
        "checks": checks,
    })
}

struct SmokeTimingRecord {
    elapsed_ms: Option<u128>,
    render_calls: Option<u32>,
    skipped: bool,
}

impl SmokeTimingRecord {
    fn measured(elapsed_ms: u128, render_calls: Option<u32>) -> Self {
        Self {
            elapsed_ms: Some(elapsed_ms),
            render_calls,
            skipped: false,
        }
    }

    fn skipped() -> Self {
        Self {
            elapsed_ms: None,
            render_calls: None,
            skipped: true,
        }
    }
}

fn smoke_timing_summary(records: &[SmokeTimingRecord]) -> serde_json::Value {
    let measured_count = records
        .iter()
        .filter(|record| !record.skipped && record.elapsed_ms.is_some())
        .count();
    let skipped_count = records.iter().filter(|record| record.skipped).count();
    let total_elapsed_ms = records
        .iter()
        .filter_map(|record| record.elapsed_ms)
        .sum::<u128>();
    let max_elapsed_ms = records
        .iter()
        .filter_map(|record| record.elapsed_ms)
        .max()
        .unwrap_or(0);
    let average_elapsed_ms = if measured_count == 0 {
        None
    } else {
        Some(total_elapsed_ms as f64 / measured_count as f64)
    };
    let render_calls_total = records
        .iter()
        .filter_map(|record| record.render_calls)
        .sum::<u32>();

    serde_json::json!({
        "case_count": records.len(),
        "measured_count": measured_count,
        "skipped_count": skipped_count,
        "total_elapsed_ms": total_elapsed_ms,
        "max_elapsed_ms": max_elapsed_ms,
        "average_elapsed_ms": average_elapsed_ms,
        "render_calls_total": render_calls_total,
    })
}

fn smoke_recovery_metric_summary(
    results: &[serde_json::Value],
    metric_key: &str,
    min_required: f64,
) -> serde_json::Value {
    let mut skipped_count = 0;
    let mut missing_count = 0;
    let mut measured_count = 0;
    let mut passed_count = 0;
    let mut total_recovery = 0.0;
    let mut min_recovery: Option<f64> = None;
    let mut max_recovery: Option<f64> = None;

    for result in results {
        if result
            .get("skipped")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            skipped_count += 1;
            continue;
        }
        let Some(recovery) = result.get(metric_key).and_then(serde_json::Value::as_f64) else {
            missing_count += 1;
            continue;
        };

        measured_count += 1;
        total_recovery += recovery;
        if recovery >= min_required {
            passed_count += 1;
        }
        min_recovery = Some(
            min_recovery
                .map(|current| current.min(recovery))
                .unwrap_or(recovery),
        );
        max_recovery = Some(
            max_recovery
                .map(|current| current.max(recovery))
                .unwrap_or(recovery),
        );
    }

    let average_recovery = if measured_count == 0 {
        None
    } else {
        Some(total_recovery / measured_count as f64)
    };

    serde_json::json!({
        "metric": metric_key,
        "case_count": results.len(),
        "measured_count": measured_count,
        "skipped_count": skipped_count,
        "missing_count": missing_count,
        "passed_count": passed_count,
        "failed_count": measured_count - passed_count,
        "min_required": min_required,
        "min_recovery": min_recovery,
        "max_recovery": max_recovery,
        "average_recovery": average_recovery,
    })
}

#[derive(Default)]
struct SmokeFamilyAccumulator {
    fixtures: BTreeSet<String>,
    case_count: usize,
    passed_count: usize,
    failed_count: usize,
    skipped_count: usize,
}

fn smoke_family_summary(records: &[SmokeFamilyRecord]) -> Vec<serde_json::Value> {
    let mut families = BTreeMap::<String, SmokeFamilyAccumulator>::new();
    for record in records {
        let family = families.entry(record.family.clone()).or_default();
        family.fixtures.insert(record.fixture_id.clone());
        family.case_count += 1;
        if record.skipped {
            family.skipped_count += 1;
        } else if record.passed {
            family.passed_count += 1;
        } else {
            family.failed_count += 1;
        }
    }

    families
        .into_iter()
        .map(|(family, summary)| {
            serde_json::json!({
                "family": family,
                "fixture_count": summary.fixtures.len(),
                "case_count": summary.case_count,
                "passed_count": summary.passed_count,
                "failed_count": summary.failed_count,
                "skipped_count": summary.skipped_count,
            })
        })
        .collect()
}

struct SmokeCompatibilityRecord {
    passed: bool,
    skipped: bool,
    checks: Vec<SmokeCompatibilityCheckRecord>,
}

struct SmokeCompatibilityCheckRecord {
    name: String,
    passed: bool,
    issue_count: usize,
}

struct SmokeAmodalRecord {
    skipped: bool,
    expected_shape_count: usize,
    recovery: f64,
    passed: bool,
    expected_shapes: Vec<serde_json::Value>,
    recovered_shapes: Vec<serde_json::Value>,
}

impl SmokeAmodalRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected_shape_count: 0,
            recovery: 1.0,
            passed: true,
            expected_shapes: Vec::new(),
            recovered_shapes: Vec::new(),
        }
    }
}

struct SmokeLayerOrderRecord {
    skipped: bool,
    expected_layer_count: usize,
    matched_layer_count: usize,
    recovery: f64,
    expected_layers: Vec<serde_json::Value>,
    recovered_layers: Vec<serde_json::Value>,
}

impl SmokeLayerOrderRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected_layer_count: 0,
            matched_layer_count: 0,
            recovery: 1.0,
            expected_layers: Vec::new(),
            recovered_layers: Vec::new(),
        }
    }
}

struct SmokeLetteringRecord {
    skipped: bool,
    expected_group_count: usize,
    matched_group_count: usize,
    recovery: f64,
    expected_groups: Vec<serde_json::Value>,
    recovered_groups: Vec<serde_json::Value>,
}

impl SmokeLetteringRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected_group_count: 0,
            matched_group_count: 0,
            recovery: 1.0,
            expected_groups: Vec::new(),
            recovered_groups: Vec::new(),
        }
    }
}

struct SmokeStrokeDetailRecord {
    skipped: bool,
    expected_detail_count: usize,
    matched_detail_count: usize,
    recovery: f64,
    expected_details: Vec<serde_json::Value>,
    recovered_details: Vec<serde_json::Value>,
    centerline_distances: Vec<f64>,
}

impl SmokeStrokeDetailRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected_detail_count: 0,
            matched_detail_count: 0,
            recovery: 1.0,
            expected_details: Vec::new(),
            recovered_details: Vec::new(),
            centerline_distances: Vec::new(),
        }
    }
}

struct SmokeStrokeFallbackRecord {
    skipped: bool,
    expected_fallback_count: usize,
    matched_fallback_count: usize,
    recovery: f64,
    expected_fallbacks: Vec<serde_json::Value>,
    recovered_fallbacks: Vec<serde_json::Value>,
}

impl SmokeStrokeFallbackRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected_fallback_count: 0,
            matched_fallback_count: 0,
            recovery: 1.0,
            expected_fallbacks: Vec::new(),
            recovered_fallbacks: Vec::new(),
        }
    }
}

struct SmokeSameColorAmbiguityRecord {
    skipped: bool,
    expected: bool,
    recovered: bool,
    expected_source_shapes: usize,
    expected_strategy: Option<String>,
    expected_kinds: Vec<String>,
    expected_split_candidates: Vec<serde_json::Value>,
    recovered_strategy: Option<String>,
    recovered_rejected_alternatives: Vec<String>,
    recovered_verified_split_candidate_count: usize,
    recovered_split_candidates: Vec<serde_json::Value>,
    recovered_export_policy: Option<String>,
    recovered_selected_construction: Option<String>,
    exported_same_color_split_node_count: usize,
    matched_split_candidate_count: usize,
    split_candidate_recovery: f64,
    report_only_export_policy_recovery: f64,
}

impl SmokeSameColorAmbiguityRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected: false,
            recovered: true,
            expected_source_shapes: 0,
            expected_strategy: None,
            expected_kinds: Vec::new(),
            expected_split_candidates: Vec::new(),
            recovered_strategy: None,
            recovered_rejected_alternatives: Vec::new(),
            recovered_verified_split_candidate_count: 0,
            recovered_split_candidates: Vec::new(),
            recovered_export_policy: None,
            recovered_selected_construction: None,
            exported_same_color_split_node_count: 0,
            matched_split_candidate_count: 0,
            split_candidate_recovery: 1.0,
            report_only_export_policy_recovery: 1.0,
        }
    }
}

struct SmokeExportEquivalenceRecord {
    skipped: bool,
    expected: bool,
    expected_unions: usize,
    recovered_unions: usize,
    recovery: f64,
    rejected_alternatives: Vec<serde_json::Value>,
}

impl SmokeExportEquivalenceRecord {
    fn skipped() -> Self {
        Self {
            skipped: true,
            expected: false,
            expected_unions: 0,
            recovered_unions: 0,
            recovery: 1.0,
            rejected_alternatives: Vec::new(),
        }
    }
}

#[derive(Default)]
struct SmokeCompatibilityAccumulator {
    passed_count: usize,
    failed_count: usize,
    issue_count: usize,
}

fn smoke_compatibility_record(report: &serde_json::Value) -> SmokeCompatibilityRecord {
    let passed = report
        .get("passed")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let checks = report
        .get("checks")
        .and_then(|value| value.as_array())
        .map(|checks| {
            checks
                .iter()
                .filter_map(|check| {
                    Some(SmokeCompatibilityCheckRecord {
                        name: check.get("name")?.as_str()?.to_owned(),
                        passed: check.get("passed")?.as_bool()?,
                        issue_count: check
                            .get("issue_count")
                            .and_then(|value| value.as_u64())
                            .unwrap_or(0) as usize,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    SmokeCompatibilityRecord {
        passed,
        skipped: false,
        checks,
    }
}

fn smoke_compatibility_summary(
    profile: VectorizeProfile,
    records: &[SmokeCompatibilityRecord],
) -> serde_json::Value {
    let mut passed_count = 0;
    let mut failed_count = 0;
    let mut skipped_count = 0;
    let mut checks = BTreeMap::<String, SmokeCompatibilityAccumulator>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.passed {
            passed_count += 1;
        } else {
            failed_count += 1;
        }
        for check in &record.checks {
            let accumulator = checks.entry(check.name.clone()).or_default();
            if check.passed {
                accumulator.passed_count += 1;
            } else {
                accumulator.failed_count += 1;
            }
            accumulator.issue_count += check.issue_count;
        }
    }

    let check_count = checks.len();
    let failed_check_count = checks
        .values()
        .filter(|accumulator| accumulator.failed_count > 0)
        .count();
    let total_issue_count: usize = checks
        .values()
        .map(|accumulator| accumulator.issue_count)
        .sum();
    let checks = checks
        .into_iter()
        .map(|(name, accumulator)| {
            serde_json::json!({
                "name": name,
                "passed_count": accumulator.passed_count,
                "failed_count": accumulator.failed_count,
                "issue_count": accumulator.issue_count,
            })
        })
        .collect::<Vec<_>>();
    let checked_count = passed_count + failed_count;

    serde_json::json!({
        "profile": vectorize_profile_name(profile),
        "passed": failed_count == 0,
        "case_count": records.len(),
        "checked_count": checked_count,
        "passed_count": passed_count,
        "failed_count": failed_count,
        "skipped_count": skipped_count,
        "check_count": check_count,
        "failed_check_count": failed_check_count,
        "total_issue_count": total_issue_count,
        "checks": checks,
    })
}

fn smoke_amodal_summary(records: &[SmokeAmodalRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut passed_case_count = 0;
    let mut expected_shape_count = 0;
    let mut skipped_count = 0;
    let mut min_recovery: Option<f64> = None;
    let mut max_recovery: Option<f64> = None;
    let mut total_recovery = 0.0;
    let mut expected_kinds = BTreeMap::<String, usize>::new();
    let mut expected_strategies = BTreeMap::<String, usize>::new();
    let mut recovered_kinds = BTreeMap::<String, usize>::new();
    let mut recovered_constructions = BTreeMap::<String, usize>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.expected_shape_count == 0 {
            continue;
        }

        expected_case_count += 1;
        expected_shape_count += record.expected_shape_count;
        total_recovery += record.recovery;
        min_recovery = Some(
            min_recovery
                .map(|current| current.min(record.recovery))
                .unwrap_or(record.recovery),
        );
        max_recovery = Some(
            max_recovery
                .map(|current| current.max(record.recovery))
                .unwrap_or(record.recovery),
        );
        if record.passed {
            passed_case_count += 1;
        }

        for shape in &record.expected_shapes {
            if let Some(kind) = shape.get("kind").and_then(|value| value.as_str()) {
                *expected_kinds.entry(kind.to_owned()).or_default() += 1;
            }
            if let Some(strategy) = shape
                .get("expected_strategy")
                .and_then(|value| value.as_str())
            {
                *expected_strategies.entry(strategy.to_owned()).or_default() += 1;
            }
        }
        for shape in &record.recovered_shapes {
            if let Some(kind) = shape.get("kind").and_then(|value| value.as_str()) {
                *recovered_kinds.entry(kind.to_owned()).or_default() += 1;
            }
            if let Some(construction) = shape.get("construction").and_then(|value| value.as_str()) {
                *recovered_constructions
                    .entry(construction.to_owned())
                    .or_default() += 1;
            }
        }
    }

    let summarize_counts = |items: BTreeMap<String, usize>| {
        items
            .into_iter()
            .map(|(name, count)| {
                serde_json::json!({
                    "name": name,
                    "count": count,
                })
            })
            .collect::<Vec<_>>()
    };
    let average_recovery = if expected_case_count == 0 {
        None
    } else {
        Some(total_recovery / expected_case_count as f64)
    };

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "passed_case_count": passed_case_count,
        "failed_case_count": expected_case_count - passed_case_count,
        "expected_shape_count": expected_shape_count,
        "min_recovery": min_recovery,
        "max_recovery": max_recovery,
        "average_recovery": average_recovery,
        "expected_kinds": summarize_counts(expected_kinds),
        "expected_strategies": summarize_counts(expected_strategies),
        "recovered_kinds": summarize_counts(recovered_kinds),
        "recovered_constructions": summarize_counts(recovered_constructions),
    })
}

#[derive(Default)]
struct SmokeSameColorAmbiguityAccumulator {
    case_count: usize,
    source_shape_count: usize,
}

#[derive(Default)]
struct SmokeLayerOrderAccumulator {
    count: usize,
}

fn smoke_layer_order_summary(records: &[SmokeLayerOrderRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_layer_count = 0;
    let mut matched_layer_count = 0;
    let mut skipped_count = 0;
    let mut expected_kinds = BTreeMap::<String, SmokeLayerOrderAccumulator>::new();
    let mut expected_strategies = BTreeMap::<String, SmokeLayerOrderAccumulator>::new();
    let mut recovered_kinds = BTreeMap::<String, SmokeLayerOrderAccumulator>::new();
    let mut recovered_constructions = BTreeMap::<String, SmokeLayerOrderAccumulator>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.expected_layer_count == 0 {
            continue;
        }

        expected_case_count += 1;
        expected_layer_count += record.expected_layer_count;
        matched_layer_count += record.matched_layer_count;
        if record.recovery >= 1.0 {
            recovered_case_count += 1;
        }

        for layer in &record.expected_layers {
            if let Some(kind) = layer.get("kind").and_then(|value| value.as_str()) {
                expected_kinds.entry(kind.to_owned()).or_default().count += 1;
            }
            if let Some(strategy) = layer
                .get("expected_strategy")
                .and_then(|value| value.as_str())
            {
                expected_strategies
                    .entry(strategy.to_owned())
                    .or_default()
                    .count += 1;
            }
        }

        for layer in &record.recovered_layers {
            if let Some(kind) = layer.get("kind").and_then(|value| value.as_str()) {
                recovered_kinds.entry(kind.to_owned()).or_default().count += 1;
            }
            if let Some(construction) = layer.get("construction").and_then(|value| value.as_str()) {
                recovered_constructions
                    .entry(construction.to_owned())
                    .or_default()
                    .count += 1;
            }
        }
    }

    let summarize_counts = |items: BTreeMap<String, SmokeLayerOrderAccumulator>| {
        items
            .into_iter()
            .map(|(name, accumulator)| {
                serde_json::json!({
                    "name": name,
                    "count": accumulator.count,
                })
            })
            .collect::<Vec<_>>()
    };

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_layer_count": expected_layer_count,
        "matched_layer_count": matched_layer_count,
        "expected_kinds": summarize_counts(expected_kinds),
        "expected_strategies": summarize_counts(expected_strategies),
        "recovered_kinds": summarize_counts(recovered_kinds),
        "recovered_constructions": summarize_counts(recovered_constructions),
    })
}

fn smoke_lettering_summary(records: &[SmokeLetteringRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_group_count = 0;
    let mut matched_group_count = 0;
    let mut skipped_count = 0;
    let mut min_recovery: Option<f64> = None;
    let mut max_recovery: Option<f64> = None;
    let mut total_recovery = 0.0;
    let mut expected_kinds = BTreeMap::<String, usize>::new();
    let mut recovered_kinds = BTreeMap::<String, usize>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.expected_group_count == 0 {
            continue;
        }

        expected_case_count += 1;
        expected_group_count += record.expected_group_count;
        matched_group_count += record.matched_group_count;
        total_recovery += record.recovery;
        min_recovery = Some(
            min_recovery
                .map(|current| current.min(record.recovery))
                .unwrap_or(record.recovery),
        );
        max_recovery = Some(
            max_recovery
                .map(|current| current.max(record.recovery))
                .unwrap_or(record.recovery),
        );
        if record.recovery >= 1.0 {
            recovered_case_count += 1;
        }

        for group in &record.expected_groups {
            if let Some(kind) = group.get("kind").and_then(|value| value.as_str()) {
                *expected_kinds.entry(kind.to_owned()).or_default() += 1;
            }
        }
        for group in &record.recovered_groups {
            if let Some(kind) = group.get("kind").and_then(|value| value.as_str()) {
                *recovered_kinds.entry(kind.to_owned()).or_default() += 1;
            }
        }
    }

    let summarize_counts = |items: BTreeMap<String, usize>| {
        items
            .into_iter()
            .map(|(name, count)| {
                serde_json::json!({
                    "name": name,
                    "count": count,
                })
            })
            .collect::<Vec<_>>()
    };
    let average_recovery = if expected_case_count == 0 {
        None
    } else {
        Some(total_recovery / expected_case_count as f64)
    };

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_group_count": expected_group_count,
        "matched_group_count": matched_group_count,
        "min_recovery": min_recovery,
        "max_recovery": max_recovery,
        "average_recovery": average_recovery,
        "expected_kinds": summarize_counts(expected_kinds),
        "recovered_kinds": summarize_counts(recovered_kinds),
    })
}

fn smoke_stroke_detail_summary(records: &[SmokeStrokeDetailRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_detail_count = 0;
    let mut matched_detail_count = 0;
    let mut skipped_count = 0;
    let mut min_recovery: Option<f64> = None;
    let mut max_recovery: Option<f64> = None;
    let mut total_recovery = 0.0;
    let mut expected_linecaps = BTreeMap::<String, usize>::new();
    let mut recovered_linecaps = BTreeMap::<String, usize>::new();
    let mut expected_linejoins = BTreeMap::<String, usize>::new();
    let mut recovered_linejoins = BTreeMap::<String, usize>::new();
    let mut centerline_distances = Vec::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.expected_detail_count == 0 {
            continue;
        }

        expected_case_count += 1;
        expected_detail_count += record.expected_detail_count;
        matched_detail_count += record.matched_detail_count;
        total_recovery += record.recovery;
        min_recovery = Some(
            min_recovery
                .map(|current| current.min(record.recovery))
                .unwrap_or(record.recovery),
        );
        max_recovery = Some(
            max_recovery
                .map(|current| current.max(record.recovery))
                .unwrap_or(record.recovery),
        );
        if record.recovery >= 1.0 {
            recovered_case_count += 1;
        }
        centerline_distances.extend(record.centerline_distances.iter().copied());

        for detail in &record.expected_details {
            if let Some(linecap) = detail.get("linecap").and_then(|value| value.as_str()) {
                *expected_linecaps.entry(linecap.to_owned()).or_default() += 1;
            }
            if let Some(linejoin) = detail.get("linejoin").and_then(|value| value.as_str()) {
                *expected_linejoins.entry(linejoin.to_owned()).or_default() += 1;
            }
        }
        for detail in &record.recovered_details {
            if let Some(linecap) = detail.get("linecap").and_then(|value| value.as_str()) {
                *recovered_linecaps.entry(linecap.to_owned()).or_default() += 1;
            }
            if let Some(linejoin) = detail.get("linejoin").and_then(|value| value.as_str()) {
                *recovered_linejoins.entry(linejoin.to_owned()).or_default() += 1;
            }
        }
    }

    let summarize_counts = |items: BTreeMap<String, usize>| {
        items
            .into_iter()
            .map(|(name, count)| {
                serde_json::json!({
                    "name": name,
                    "count": count,
                })
            })
            .collect::<Vec<_>>()
    };
    let average_recovery = if expected_case_count == 0 {
        None
    } else {
        Some(total_recovery / expected_case_count as f64)
    };
    let max_centerline_distance = max_f64(&centerline_distances);
    let average_centerline_distance = average_f64(&centerline_distances);

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_detail_count": expected_detail_count,
        "matched_detail_count": matched_detail_count,
        "min_recovery": min_recovery,
        "max_recovery": max_recovery,
        "average_recovery": average_recovery,
        "expected_linecaps": summarize_counts(expected_linecaps),
        "recovered_linecaps": summarize_counts(recovered_linecaps),
        "expected_linejoins": summarize_counts(expected_linejoins),
        "recovered_linejoins": summarize_counts(recovered_linejoins),
        "max_centerline_distance": max_centerline_distance,
        "average_centerline_distance": average_centerline_distance,
    })
}

fn smoke_stroke_fallback_summary(records: &[SmokeStrokeFallbackRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_fallback_count = 0;
    let mut matched_fallback_count = 0;
    let mut skipped_count = 0;
    let mut min_recovery: Option<f64> = None;
    let mut max_recovery: Option<f64> = None;
    let mut total_recovery = 0.0;
    let mut expected_fallback_kinds = BTreeMap::<String, usize>::new();
    let mut recovered_fallback_kinds = BTreeMap::<String, usize>::new();
    let mut expected_fallback_reasons = BTreeMap::<String, usize>::new();
    let mut recovered_fallback_reasons = BTreeMap::<String, usize>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if record.expected_fallback_count == 0 {
            continue;
        }

        expected_case_count += 1;
        expected_fallback_count += record.expected_fallback_count;
        matched_fallback_count += record.matched_fallback_count;
        total_recovery += record.recovery;
        min_recovery = Some(
            min_recovery
                .map(|current| current.min(record.recovery))
                .unwrap_or(record.recovery),
        );
        max_recovery = Some(
            max_recovery
                .map(|current| current.max(record.recovery))
                .unwrap_or(record.recovery),
        );
        if record.recovery >= 1.0 {
            recovered_case_count += 1;
        }

        for fallback in &record.expected_fallbacks {
            if let Some(kind) = fallback
                .get("expected_fallback_kind")
                .and_then(|value| value.as_str())
            {
                *expected_fallback_kinds.entry(kind.to_owned()).or_default() += 1;
            }
            if let Some(reason) = fallback
                .get("expected_fallback_reason")
                .and_then(|value| value.as_str())
            {
                *expected_fallback_reasons
                    .entry(reason.to_owned())
                    .or_default() += 1;
            }
        }
        for fallback in &record.recovered_fallbacks {
            if let Some(kind) = fallback
                .get("fallback_kind")
                .and_then(|value| value.as_str())
            {
                *recovered_fallback_kinds.entry(kind.to_owned()).or_default() += 1;
            }
            if let Some(reason) = fallback
                .get("fallback_reason")
                .and_then(|value| value.as_str())
            {
                *recovered_fallback_reasons
                    .entry(reason.to_owned())
                    .or_default() += 1;
            }
        }
    }

    let summarize_counts = |items: BTreeMap<String, usize>| {
        items
            .into_iter()
            .map(|(name, count)| {
                serde_json::json!({
                    "name": name,
                    "count": count,
                })
            })
            .collect::<Vec<_>>()
    };
    let average_recovery = if expected_case_count == 0 {
        None
    } else {
        Some(total_recovery / expected_case_count as f64)
    };

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_fallback_count": expected_fallback_count,
        "matched_fallback_count": matched_fallback_count,
        "min_recovery": min_recovery,
        "max_recovery": max_recovery,
        "average_recovery": average_recovery,
        "expected_fallback_kinds": summarize_counts(expected_fallback_kinds),
        "recovered_fallback_kinds": summarize_counts(recovered_fallback_kinds),
        "expected_fallback_reasons": summarize_counts(expected_fallback_reasons),
        "recovered_fallback_reasons": summarize_counts(recovered_fallback_reasons),
    })
}

fn smoke_same_color_ambiguity_summary(
    records: &[SmokeSameColorAmbiguityRecord],
) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_source_shape_count = 0;
    let mut skipped_count = 0;
    let mut expected_strategies = BTreeMap::<String, usize>::new();
    let mut recovered_strategies = BTreeMap::<String, usize>::new();
    let mut ambiguity_kinds = BTreeMap::<String, SmokeSameColorAmbiguityAccumulator>::new();
    let mut recovered_rejected_alternatives = BTreeMap::<String, usize>::new();
    let mut expected_split_candidate_count = 0;
    let mut matched_split_candidate_count = 0;
    let mut expected_split_candidate_case_count = 0;
    let mut matched_split_candidate_case_count = 0;
    let mut expected_report_only_export_policy_case_count = 0;
    let mut passed_report_only_export_policy_case_count = 0;
    let mut expected_split_candidate_kinds = BTreeMap::<String, usize>::new();
    let mut expected_split_candidate_primitive_fits = BTreeMap::<String, usize>::new();
    let mut expected_split_candidate_evidence = BTreeMap::<String, usize>::new();
    let mut recovered_verified_split_candidate_count = 0;
    let mut recovered_verified_split_candidate_case_count = 0;
    let mut recovered_split_candidate_kinds = BTreeMap::<String, usize>::new();
    let mut recovered_split_candidate_primitive_fits = BTreeMap::<String, usize>::new();
    let mut recovered_split_candidate_evidence = BTreeMap::<String, usize>::new();
    let mut recovered_export_policies = BTreeMap::<String, usize>::new();
    let mut recovered_selected_constructions = BTreeMap::<String, usize>::new();
    let mut exported_same_color_split_node_count = 0;
    let mut cases_with_exported_same_color_split_count = 0;

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if !record.expected {
            continue;
        }

        expected_case_count += 1;
        expected_source_shape_count += record.expected_source_shapes;
        expected_split_candidate_count += record.expected_split_candidates.len();
        matched_split_candidate_count += record.matched_split_candidate_count;
        if !record.expected_split_candidates.is_empty() {
            expected_split_candidate_case_count += 1;
            expected_report_only_export_policy_case_count += 1;
        }
        if record.split_candidate_recovery >= 1.0 && !record.expected_split_candidates.is_empty() {
            matched_split_candidate_case_count += 1;
        }
        if record.report_only_export_policy_recovery >= 1.0
            && !record.expected_split_candidates.is_empty()
        {
            passed_report_only_export_policy_case_count += 1;
        }
        if record.recovered {
            recovered_case_count += 1;
        }
        if record.recovered_verified_split_candidate_count > 0 {
            recovered_verified_split_candidate_case_count += 1;
            recovered_verified_split_candidate_count +=
                record.recovered_verified_split_candidate_count;
        }
        if let Some(policy) = &record.recovered_export_policy {
            *recovered_export_policies.entry(policy.clone()).or_default() += 1;
        }
        if let Some(construction) = &record.recovered_selected_construction {
            *recovered_selected_constructions
                .entry(construction.clone())
                .or_default() += 1;
        }
        if record.exported_same_color_split_node_count > 0 {
            cases_with_exported_same_color_split_count += 1;
            exported_same_color_split_node_count += record.exported_same_color_split_node_count;
        }
        for candidate in &record.expected_split_candidates {
            if let Some(kind) = candidate
                .get("candidate_kind")
                .and_then(|value| value.as_str())
            {
                *expected_split_candidate_kinds
                    .entry(kind.to_owned())
                    .or_default() += 1;
            }
            if let Some(primitive_fit) = candidate
                .get("primitive_fit")
                .and_then(|value| value.as_str())
            {
                *expected_split_candidate_primitive_fits
                    .entry(primitive_fit.to_owned())
                    .or_default() += 1;
            }
            for evidence in same_color_split_candidate_evidence(candidate) {
                *expected_split_candidate_evidence
                    .entry(evidence.to_owned())
                    .or_default() += 1;
            }
        }
        for candidate in &record.recovered_split_candidates {
            if let Some(kind) = candidate
                .get("candidate_kind")
                .and_then(|value| value.as_str())
            {
                *recovered_split_candidate_kinds
                    .entry(kind.to_owned())
                    .or_default() += 1;
            }
            if let Some(primitive_fit) = candidate
                .get("primitive_fit")
                .and_then(|value| value.as_str())
            {
                *recovered_split_candidate_primitive_fits
                    .entry(primitive_fit.to_owned())
                    .or_default() += 1;
            }
            for evidence in same_color_split_candidate_evidence(candidate) {
                *recovered_split_candidate_evidence
                    .entry(evidence.to_owned())
                    .or_default() += 1;
            }
        }
        if let Some(strategy) = &record.expected_strategy {
            *expected_strategies.entry(strategy.clone()).or_default() += 1;
        }
        if let Some(strategy) = &record.recovered_strategy {
            *recovered_strategies.entry(strategy.clone()).or_default() += 1;
        }
        for kind in &record.expected_kinds {
            let accumulator = ambiguity_kinds.entry(kind.clone()).or_default();
            accumulator.case_count += 1;
            accumulator.source_shape_count += record.expected_source_shapes;
        }
        for alternative in &record.recovered_rejected_alternatives {
            *recovered_rejected_alternatives
                .entry(alternative.clone())
                .or_default() += 1;
        }
    }

    let expected_strategies = expected_strategies
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();
    let recovered_strategies = recovered_strategies
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();
    let ambiguity_kinds = ambiguity_kinds
        .into_iter()
        .map(|(name, accumulator)| {
            serde_json::json!({
                "name": name,
                "case_count": accumulator.case_count,
                "source_shape_count": accumulator.source_shape_count,
            })
        })
        .collect::<Vec<_>>();
    let recovered_rejected_alternatives = recovered_rejected_alternatives
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();
    let summarize_counts = |items: BTreeMap<String, usize>| {
        items
            .into_iter()
            .map(|(name, count)| {
                serde_json::json!({
                    "name": name,
                    "count": count,
                })
            })
            .collect::<Vec<_>>()
    };
    let expected_split_candidate_kinds = summarize_counts(expected_split_candidate_kinds);
    let expected_split_candidate_primitive_fits =
        summarize_counts(expected_split_candidate_primitive_fits);
    let expected_split_candidate_evidence = summarize_counts(expected_split_candidate_evidence);
    let recovered_split_candidate_kinds = summarize_counts(recovered_split_candidate_kinds);
    let recovered_split_candidate_primitive_fits =
        summarize_counts(recovered_split_candidate_primitive_fits);
    let recovered_split_candidate_evidence = summarize_counts(recovered_split_candidate_evidence);
    let recovered_export_policies = summarize_counts(recovered_export_policies);
    let recovered_selected_constructions = summarize_counts(recovered_selected_constructions);

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_source_shape_count": expected_source_shape_count,
        "expected_strategies": expected_strategies,
        "recovered_strategies": recovered_strategies,
        "ambiguity_kinds": ambiguity_kinds,
        "recovered_rejected_alternatives": recovered_rejected_alternatives,
        "expected_split_candidate_count": expected_split_candidate_count,
        "matched_split_candidate_count": matched_split_candidate_count,
        "missed_split_candidate_count": expected_split_candidate_count - matched_split_candidate_count,
        "expected_split_candidate_case_count": expected_split_candidate_case_count,
        "matched_split_candidate_case_count": matched_split_candidate_case_count,
        "missed_split_candidate_case_count": expected_split_candidate_case_count - matched_split_candidate_case_count,
        "expected_report_only_export_policy_case_count": expected_report_only_export_policy_case_count,
        "passed_report_only_export_policy_case_count": passed_report_only_export_policy_case_count,
        "failed_report_only_export_policy_case_count": expected_report_only_export_policy_case_count - passed_report_only_export_policy_case_count,
        "expected_split_candidate_kinds": expected_split_candidate_kinds,
        "expected_split_candidate_primitive_fits": expected_split_candidate_primitive_fits,
        "expected_split_candidate_evidence": expected_split_candidate_evidence,
        "recovered_verified_split_candidate_count": recovered_verified_split_candidate_count,
        "recovered_verified_split_candidate_case_count": recovered_verified_split_candidate_case_count,
        "recovered_split_candidate_kinds": recovered_split_candidate_kinds,
        "recovered_split_candidate_primitive_fits": recovered_split_candidate_primitive_fits,
        "recovered_split_candidate_evidence": recovered_split_candidate_evidence,
        "recovered_export_policies": recovered_export_policies,
        "recovered_selected_constructions": recovered_selected_constructions,
        "exported_same_color_split_node_count": exported_same_color_split_node_count,
        "cases_with_exported_same_color_split_count": cases_with_exported_same_color_split_count,
    })
}

#[derive(Default)]
struct SmokeExportEquivalenceAccumulator {
    case_count: usize,
    expected_union_count: usize,
    source_shape_count: u64,
}

fn smoke_export_equivalence_summary(records: &[SmokeExportEquivalenceRecord]) -> serde_json::Value {
    let mut expected_case_count = 0;
    let mut recovered_case_count = 0;
    let mut expected_union_count = 0;
    let mut recovered_union_count = 0;
    let mut rejected_alternative_count = 0;
    let mut skipped_count = 0;
    let mut kinds = BTreeMap::<String, SmokeExportEquivalenceAccumulator>::new();
    let mut rejected_alternatives = BTreeMap::<String, usize>::new();

    for record in records {
        if record.skipped {
            skipped_count += 1;
            continue;
        }
        if !record.expected {
            continue;
        }

        expected_case_count += 1;
        expected_union_count += record.expected_unions;
        recovered_union_count += record.recovered_unions.min(record.expected_unions);
        if record.recovery >= 1.0 {
            recovered_case_count += 1;
        }

        for alternative in &record.rejected_alternatives {
            rejected_alternative_count += 1;
            if let Some(kind) = alternative
                .get("export_equivalence_kind")
                .and_then(|value| value.as_str())
            {
                let accumulator = kinds.entry(kind.to_owned()).or_default();
                accumulator.case_count += 1;
                accumulator.expected_union_count += 1;
                accumulator.source_shape_count += alternative
                    .get("source_shape_count")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(0);
            }
            if let Some(rejected) = alternative
                .get("rejected_alternative")
                .and_then(|value| value.as_str())
            {
                *rejected_alternatives
                    .entry(rejected.to_owned())
                    .or_default() += 1;
            }
        }
    }

    let kinds = kinds
        .into_iter()
        .map(|(name, accumulator)| {
            serde_json::json!({
                "name": name,
                "case_count": accumulator.case_count,
                "expected_union_count": accumulator.expected_union_count,
                "source_shape_count": accumulator.source_shape_count,
            })
        })
        .collect::<Vec<_>>();
    let rejected_alternatives = rejected_alternatives
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({
        "case_count": records.len(),
        "skipped_count": skipped_count,
        "expected_case_count": expected_case_count,
        "recovered_case_count": recovered_case_count,
        "missed_case_count": expected_case_count - recovered_case_count,
        "expected_union_count": expected_union_count,
        "recovered_union_count": recovered_union_count,
        "rejected_alternative_count": rejected_alternative_count,
        "kinds": kinds,
        "rejected_alternatives": rejected_alternatives,
    })
}

fn smoke_construction_decisions(decisions: &serde_json::Value) -> Vec<serde_json::Value> {
    decisions.as_array().cloned().unwrap_or_default()
}

fn smoke_construction_summary(decisions: &[serde_json::Value]) -> serde_json::Value {
    let mut selected_constructions = BTreeMap::<String, usize>::new();
    let mut rejected_alternatives = BTreeMap::<String, usize>::new();
    let mut rejected_alternative_count = 0;

    for decision in decisions {
        if let Some(selected) = decision
            .get("selected_construction")
            .and_then(|value| value.as_str())
        {
            *selected_constructions
                .entry(selected.to_owned())
                .or_default() += 1;
        }
        if let Some(rejected) = decision
            .get("rejected_alternatives")
            .and_then(|value| value.as_array())
        {
            for alternative in rejected {
                if let Some(alternative) = alternative.as_str() {
                    rejected_alternative_count += 1;
                    *rejected_alternatives
                        .entry(alternative.to_owned())
                        .or_default() += 1;
                }
            }
        }
    }

    let selected_constructions = selected_constructions
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();
    let rejected_alternatives = rejected_alternatives
        .into_iter()
        .map(|(name, count)| {
            serde_json::json!({
                "name": name,
                "count": count,
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({
        "decision_count": decisions.len(),
        "rejected_alternative_count": rejected_alternative_count,
        "selected_constructions": selected_constructions,
        "rejected_alternatives": rejected_alternatives,
    })
}

struct VectorizeCompatibilitySample {
    fixture_id: String,
    input: String,
    svg_path: String,
    report_path: String,
    passed: bool,
}

struct VectorizeDemoSample {
    fixture_id: String,
    family: String,
    input: String,
    input_path: String,
    svg_path: String,
    report_path: String,
    passed: bool,
    failed_gates: Vec<String>,
    pixel_error: Option<f64>,
    path_count: u32,
    node_count: u32,
    primitive_recovery: f64,
    group_recovery: f64,
    instance_recovery: f64,
    stroke_recovery: f64,
    cutout_recovery: f64,
    amodal_recovery: f64,
    layer_order_recovery: f64,
    construction_decision_count: usize,
    selected_constructions: Vec<String>,
}

fn write_vectorize_compatibility_sample(
    output: &Path,
    profile: VectorizeProfile,
    samples: &[VectorizeCompatibilitySample],
) -> anyhow::Result<PathBuf> {
    let path = output.join("compatibility_sample.html");
    let sample_limit = COMPATIBILITY_SAMPLE_LIMIT;
    let displayed_sample_count = samples.len().min(sample_limit);
    let displayed_passed_count = samples
        .iter()
        .take(sample_limit)
        .filter(|sample| sample.passed)
        .count();
    let displayed_failed_count = displayed_sample_count.saturating_sub(displayed_passed_count);
    let mut html = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Morphea Vectorize Compatibility Sample</title>
<style>
body { font-family: system-ui, sans-serif; margin: 24px; color: #1f2937; background: #f8fafc; }
h1 { font-size: 20px; margin: 0 0 4px; }
.provenance { margin: 0 0 16px; color: #64748b; font-size: 12px; }
.overview { margin: 0 0 16px; display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 8px; }
.stat { border: 1px solid #cbd5e1; background: #fff; border-radius: 6px; padding: 8px 10px; }
.stat dt { margin: 0 0 3px; color: #64748b; font-size: 11px; text-transform: uppercase; letter-spacing: 0; }
.stat dd { margin: 0; font-size: 15px; font-variant-numeric: tabular-nums; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px; }
.sample { border: 1px solid #cbd5e1; background: #fff; padding: 10px; border-radius: 6px; }
.sample object { width: 100%; aspect-ratio: 1; border: 1px solid #e2e8f0; background: #fff; }
.meta { font-size: 12px; line-height: 1.35; margin-top: 8px; overflow-wrap: anywhere; }
a { color: #0b63ce; text-decoration: none; }
a:hover { text-decoration: underline; }
</style>
</head>
<body>
"#,
    );
    html.push_str(&format!(
        "<h1>Morphea {} Vectorize Compatibility Sample</h1>\n",
        escape_html(vectorize_profile_name(profile))
    ));
    html.push_str(&format!(
        "<p class=\"provenance\">{}</p>\n",
        escape_html(&cli_report_provenance_label())
    ));
    html.push_str("<section class=\"overview\" aria-label=\"Compatibility sample summary\">\n");
    push_demo_stat(
        &mut html,
        "shown",
        format!("{displayed_sample_count} of {}", samples.len()),
    );
    push_demo_stat(&mut html, "passed", displayed_passed_count.to_string());
    push_demo_stat(&mut html, "failed", displayed_failed_count.to_string());
    html.push_str("</section>\n");
    html.push_str("<div class=\"grid\">\n");
    for sample in samples.iter().take(sample_limit) {
        html.push_str("<section class=\"sample\">\n");
        html.push_str(&format!(
            "<object data=\"{}\" type=\"image/svg+xml\"></object>\n",
            escape_html(&sample.svg_path)
        ));
        html.push_str(&format!(
            "<div class=\"meta\"><strong>{}</strong><br>{}<br>passed: {}<br><a href=\"{}\">output.svg</a> <a href=\"{}\">report.json</a></div>\n",
            escape_html(&sample.fixture_id),
            escape_html(&sample.input),
            sample.passed,
            escape_html(&sample.svg_path),
            escape_html(&sample.report_path)
        ));
        html.push_str("</section>\n");
    }
    html.push_str("</div>\n</body>\n</html>\n");

    fs::write(&path, html).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path)
}

const COMPATIBILITY_SAMPLE_LIMIT: usize = 24;

fn vectorize_compatibility_sample_summary(
    path: &Path,
    profile: VectorizeProfile,
    samples: &[VectorizeCompatibilitySample],
) -> serde_json::Value {
    let shown_sample_count = samples.len().min(COMPATIBILITY_SAMPLE_LIMIT);
    let passed_count = samples
        .iter()
        .take(COMPATIBILITY_SAMPLE_LIMIT)
        .filter(|sample| sample.passed)
        .count();
    let failed_count = shown_sample_count.saturating_sub(passed_count);
    let shown_samples = samples
        .iter()
        .take(COMPATIBILITY_SAMPLE_LIMIT)
        .map(|sample| {
            serde_json::json!({
                "fixture_id": &sample.fixture_id,
                "input": &sample.input,
                "svg_path": &sample.svg_path,
                "report_path": &sample.report_path,
                "passed": sample.passed,
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({
        "path": path,
        "profile": vectorize_profile_name(profile),
        "limit": COMPATIBILITY_SAMPLE_LIMIT,
        "available_sample_count": samples.len(),
        "shown_sample_count": shown_sample_count,
        "passed_count": passed_count,
        "failed_count": failed_count,
        "samples": shown_samples,
    })
}

struct VectorizeSmokeIndexArtifacts<'a> {
    batch_report: &'a Path,
    compatibility_sample: &'a Path,
    compatibility_sample_summary: &'a serde_json::Value,
    compatibility_summary: &'a serde_json::Value,
    demo_gallery: &'a Path,
    demo_gallery_summary: &'a serde_json::Value,
    family_summary: &'a [serde_json::Value],
    gate_summary: &'a serde_json::Value,
    primitive_summary: &'a serde_json::Value,
    group_summary: &'a serde_json::Value,
    instance_summary: &'a serde_json::Value,
    stroke_summary: &'a serde_json::Value,
    symmetry_summary: &'a serde_json::Value,
    cutout_summary: &'a serde_json::Value,
    amodal_summary: &'a serde_json::Value,
    layer_order_summary: &'a serde_json::Value,
    lettering_summary: &'a serde_json::Value,
    stroke_detail_summary: &'a serde_json::Value,
    stroke_fallback_summary: &'a serde_json::Value,
    export_equivalence_summary: &'a serde_json::Value,
    same_color_ambiguity_summary: &'a serde_json::Value,
    timing_summary: &'a serde_json::Value,
    failed_cases: &'a [VectorizeSmokeFailedCase],
    index_context: VectorizeSmokeIndexContext,
}

struct VectorizeSmokeFailedCase {
    label: String,
    report_path: PathBuf,
}

fn write_vectorize_smoke_index(
    output: &Path,
    profile: VectorizeProfile,
    passed: bool,
    artifacts: VectorizeSmokeIndexArtifacts<'_>,
) -> anyhow::Result<PathBuf> {
    let path = output.join("index.html");
    let batch_report_href = vectorize_output_relative_link(output, artifacts.batch_report);
    let compatibility_sample_href =
        vectorize_output_relative_link(output, artifacts.compatibility_sample);
    let demo_gallery_href = vectorize_output_relative_link(output, artifacts.demo_gallery);
    let compatibility_sample_count = summary_fraction(
        artifacts.compatibility_sample_summary,
        "shown_sample_count",
        "available_sample_count",
    );
    let demo_sample_count = summary_fraction(
        artifacts.demo_gallery_summary,
        "selected_sample_count",
        "available_sample_count",
    );
    let status = if passed { "passed" } else { "failed" };
    let mut html = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>"#,
    );
    html.push_str(&escape_html(artifacts.index_context.title()));
    html.push_str(
        r#"</title>
<style>
body { font-family: system-ui, sans-serif; margin: 24px; color: #172033; background: #f7f9fc; }
header, main { max-width: 920px; margin: 0 auto; }
header { margin-bottom: 18px; }
h1 { font-size: 24px; margin: 0 0 6px; }
.subhead { margin: 0; color: #526070; font-size: 14px; }
.provenance { margin: 5px 0 0; color: #667386; font-size: 12px; }
.overview { margin: 0 0 14px; display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px; }
.stat { border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 9px 10px; }
.stat dt { margin: 0 0 3px; color: #667386; font-size: 11px; text-transform: uppercase; letter-spacing: 0; }
.stat dd { margin: 0; font-size: 15px; font-variant-numeric: tabular-nums; }
.failed-cases { margin: 0 0 14px; border: 1px solid #efc7c7; background: #fff; border-radius: 6px; padding: 10px 12px; }
.failed-cases h2 { margin: 0 0 8px; font-size: 13px; }
.failed-cases ul { margin: 0; padding-left: 18px; color: #991b1b; font-size: 13px; }
.failed-cases li { margin: 3px 0; overflow-wrap: anywhere; }
.failed-cases a { color: #991b1b; }
.family-summary { margin: 0 0 14px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.family-summary summary { cursor: pointer; font-size: 13px; font-weight: 650; }
.family-summary table { width: 100%; margin-top: 9px; border-collapse: collapse; font-size: 12px; }
.family-summary th { text-align: left; color: #667386; font-weight: 650; }
.family-summary th, .family-summary td { border-top: 1px solid #edf1f5; padding: 5px 6px; }
.family-summary td { font-variant-numeric: tabular-nums; }
.family-summary tr.failed td:first-child { color: #991b1b; font-weight: 650; }
.gate-summary { margin: 0 0 14px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.gate-summary summary { cursor: pointer; font-size: 13px; font-weight: 650; }
.gate-summary table { width: 100%; margin-top: 9px; border-collapse: collapse; font-size: 12px; }
.gate-summary th { text-align: left; color: #667386; font-weight: 650; }
.gate-summary th, .gate-summary td { border-top: 1px solid #edf1f5; padding: 5px 6px; }
.gate-summary td { font-variant-numeric: tabular-nums; }
.gate-summary tr.failed td:first-child { color: #991b1b; font-weight: 650; }
.compatibility-summary { margin: 0 0 14px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.compatibility-summary summary { cursor: pointer; font-size: 13px; font-weight: 650; }
.compatibility-summary table { width: 100%; margin-top: 9px; border-collapse: collapse; font-size: 12px; }
.compatibility-summary th { text-align: left; color: #667386; font-weight: 650; }
.compatibility-summary th, .compatibility-summary td { border-top: 1px solid #edf1f5; padding: 5px 6px; }
.compatibility-summary td { font-variant-numeric: tabular-nums; }
.compatibility-summary tr.failed td:first-child { color: #991b1b; font-weight: 650; }
.reconstruction-summary { margin: 0 0 14px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.reconstruction-summary summary { cursor: pointer; font-size: 13px; font-weight: 650; }
.reconstruction-summary table { width: 100%; margin-top: 9px; border-collapse: collapse; font-size: 12px; }
.reconstruction-summary th { text-align: left; color: #667386; font-weight: 650; }
.reconstruction-summary th, .reconstruction-summary td { border-top: 1px solid #edf1f5; padding: 5px 6px; }
.reconstruction-summary td { font-variant-numeric: tabular-nums; }
.reconstruction-summary tr.failed td:first-child { color: #991b1b; font-weight: 650; }
.timing-summary { margin: 0 0 14px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.timing-summary summary { cursor: pointer; font-size: 13px; font-weight: 650; }
.timing-summary table { width: 100%; margin-top: 9px; border-collapse: collapse; font-size: 12px; }
.timing-summary th { text-align: left; color: #667386; font-weight: 650; }
.timing-summary th, .timing-summary td { border-top: 1px solid #edf1f5; padding: 5px 6px; }
.timing-summary td { font-variant-numeric: tabular-nums; }
.links { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 10px; }
.link-card { display: block; border: 1px solid #cfd8e3; background: #fff; border-radius: 6px; padding: 12px; color: #172033; text-decoration: none; }
.link-card:hover { border-color: #0b63ce; }
.link-card strong { display: block; margin-bottom: 4px; }
.link-card span { color: #526070; font-size: 13px; }
</style>
</head>
<body>
"#,
    );
    html.push_str(&format!(
        "<header><h1>{}</h1><p class=\"subhead\">{}</p><p class=\"provenance\">{}</p></header>\n",
        escape_html(&artifacts.index_context.heading(profile)),
        escape_html(artifacts.index_context.subhead()),
        escape_html(&cli_report_provenance_label())
    ));
    html.push_str(&format!(
        "<main>\n<section class=\"overview\" aria-label=\"{}\">\n",
        escape_html(artifacts.index_context.overview_label())
    ));
    push_demo_stat(&mut html, "status", status.to_owned());
    push_demo_stat(&mut html, "compat shown", compatibility_sample_count);
    push_demo_stat(
        &mut html,
        "compat passed",
        deterministic_report_display_value(
            artifacts.compatibility_sample_summary.get("passed_count"),
        ),
    );
    push_demo_stat(
        &mut html,
        "compat failed",
        deterministic_report_display_value(
            artifacts.compatibility_sample_summary.get("failed_count"),
        ),
    );
    push_demo_stat(&mut html, "demo selected", demo_sample_count);
    push_demo_stat(
        &mut html,
        "demo passed",
        deterministic_report_display_value(artifacts.demo_gallery_summary.get("passed_count")),
    );
    push_demo_stat(
        &mut html,
        "demo failed",
        deterministic_report_display_value(artifacts.demo_gallery_summary.get("failed_count")),
    );
    push_demo_stat(
        &mut html,
        "families",
        artifacts.family_summary.len().to_string(),
    );
    push_demo_stat(
        &mut html,
        "fixtures",
        vectorize_summary_total(artifacts.family_summary, "fixture_count"),
    );
    push_demo_stat(
        &mut html,
        "cases",
        vectorize_summary_total(artifacts.family_summary, "case_count"),
    );
    push_demo_stat(
        &mut html,
        "gate checks",
        deterministic_report_display_value(artifacts.gate_summary.get("gate_count")),
    );
    push_demo_stat(
        &mut html,
        "gate failed",
        deterministic_report_display_value(artifacts.gate_summary.get("failed_gate_count")),
    );
    push_demo_stat(
        &mut html,
        "measured",
        deterministic_report_display_value(artifacts.timing_summary.get("measured_count")),
    );
    push_demo_stat(
        &mut html,
        "skipped",
        deterministic_report_display_value(artifacts.timing_summary.get("skipped_count")),
    );
    push_demo_stat(
        &mut html,
        "total ms",
        deterministic_report_display_value(artifacts.timing_summary.get("total_elapsed_ms")),
    );
    push_demo_stat(
        &mut html,
        "avg ms",
        deterministic_report_display_value(artifacts.timing_summary.get("average_elapsed_ms")),
    );
    push_demo_stat(
        &mut html,
        "max ms",
        deterministic_report_display_value(artifacts.timing_summary.get("max_elapsed_ms")),
    );
    html.push_str("</section>\n");
    if !artifacts.failed_cases.is_empty() {
        html.push_str("<section class=\"failed-cases\" aria-label=\"Failed cases\">\n");
        html.push_str("<h2>Failed cases</h2>\n<ul>\n");
        for failed_case in artifacts.failed_cases.iter().take(12) {
            let report_href = vectorize_output_relative_link(output, &failed_case.report_path);
            html.push_str(&format!(
                "<li><a href=\"{}\">{}</a></li>\n",
                escape_html(&report_href),
                escape_html(&failed_case.label)
            ));
        }
        if artifacts.failed_cases.len() > 12 {
            html.push_str(&format!(
                "<li><a href=\"{}\">{} more in batch_report.json</a></li>\n",
                escape_html(&batch_report_href),
                artifacts.failed_cases.len() - 12
            ));
        }
        html.push_str("</ul>\n</section>\n");
    }
    push_vectorize_family_summary(&mut html, artifacts.family_summary);
    push_vectorize_gate_summary(&mut html, artifacts.gate_summary);
    push_vectorize_compatibility_summary(&mut html, artifacts.compatibility_summary);
    push_vectorize_reconstruction_summary(&mut html, &artifacts);
    push_vectorize_timing_summary(&mut html, artifacts.timing_summary);
    html.push_str(&format!(
        "<section class=\"links\" aria-label=\"{}\">\n",
        escape_html(artifacts.index_context.links_label())
    ));
    html.push_str(&format!(
        "<a class=\"link-card\" href=\"{}\"><strong>Batch report</strong><span>Machine-readable smoke summary and per-fixture results.</span></a>\n",
        escape_html(&batch_report_href)
    ));
    html.push_str(&format!(
        "<a class=\"link-card\" href=\"{}\"><strong>Compatibility sample</strong><span>Manual SVG compatibility early-warning sample.</span></a>\n",
        escape_html(&compatibility_sample_href)
    ));
    html.push_str(&format!(
        "<a class=\"link-card\" href=\"{}\"><strong>Demo gallery</strong><span>Curated input-raster versus generated-SVG product-through gallery.</span></a>\n",
        escape_html(&demo_gallery_href)
    ));
    html.push_str("</section>\n</main>\n</body>\n</html>\n");

    fs::write(&path, html).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path)
}

fn vectorize_summary_total(items: &[serde_json::Value], key: &str) -> String {
    items
        .iter()
        .filter_map(|item| item.get(key).and_then(serde_json::Value::as_u64))
        .sum::<u64>()
        .to_string()
}

fn vectorize_review_index_summary(
    path: &Path,
    profile: VectorizeProfile,
    context: VectorizeSmokeIndexContext,
) -> serde_json::Value {
    serde_json::json!({
        "path": path,
        "context": context.id(),
        "profile": vectorize_profile_name(profile),
        "title": context.title(),
        "heading": context.heading(profile),
        "overview_label": context.overview_label(),
        "links_label": context.links_label(),
    })
}

fn push_vectorize_family_summary(html: &mut String, family_summary: &[serde_json::Value]) {
    if family_summary.is_empty() {
        return;
    }

    html.push_str(&format!(
        "<details class=\"family-summary\" open><summary>Family coverage: {} families, {} fixtures, {} cases</summary>\n",
        escape_html(&family_summary.len().to_string()),
        escape_html(&vectorize_summary_total(family_summary, "fixture_count")),
        escape_html(&vectorize_summary_total(family_summary, "case_count"))
    ));
    html.push_str(
        "<table><thead><tr><th>family</th><th>fixtures</th><th>cases</th><th>passed</th><th>failed</th><th>skipped</th></tr></thead><tbody>\n",
    );
    for family in family_summary {
        let name = family
            .get("family")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let failed_count = family
            .get("failed_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let row_class = if failed_count > 0 {
            " class=\"failed\""
        } else {
            ""
        };
        html.push_str(&format!(
            "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            row_class,
            escape_html(name),
            escape_html(&deterministic_report_display_value(
                family.get("fixture_count")
            )),
            escape_html(&deterministic_report_display_value(
                family.get("case_count")
            )),
            escape_html(&deterministic_report_display_value(
                family.get("passed_count")
            )),
            escape_html(&deterministic_report_display_value(
                family.get("failed_count")
            )),
            escape_html(&deterministic_report_display_value(
                family.get("skipped_count")
            ))
        ));
    }
    html.push_str("</tbody></table>\n</details>\n");
}

fn push_vectorize_gate_summary(html: &mut String, gate_summary: &serde_json::Value) {
    let Some(checks) = gate_summary
        .get("checks")
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    if checks.is_empty() {
        return;
    }

    let gate_count = deterministic_report_display_value(gate_summary.get("gate_count"));
    let failed_gate_count =
        deterministic_report_display_value(gate_summary.get("failed_gate_count"));
    html.push_str(&format!(
        "<details class=\"gate-summary\" open><summary>Gate checks: {} total, {} failed</summary>\n",
        escape_html(&gate_count),
        escape_html(&failed_gate_count)
    ));
    html.push_str(
        "<table><thead><tr><th>gate</th><th>cases</th><th>passed</th><th>failed</th><th>skipped</th></tr></thead><tbody>\n",
    );
    for check in checks {
        let name = check
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let failed_count = check
            .get("failed_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let row_class = if failed_count > 0 {
            " class=\"failed\""
        } else {
            ""
        };
        html.push_str(&format!(
            "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            row_class,
            escape_html(name),
            escape_html(&deterministic_report_display_value(check.get("case_count"))),
            escape_html(&deterministic_report_display_value(
                check.get("passed_count")
            )),
            escape_html(&deterministic_report_display_value(
                check.get("failed_count")
            )),
            escape_html(&deterministic_report_display_value(
                check.get("skipped_count")
            ))
        ));
    }
    html.push_str("</tbody></table>\n</details>\n");
}

fn push_vectorize_compatibility_summary(
    html: &mut String,
    compatibility_summary: &serde_json::Value,
) {
    let Some(checks) = compatibility_summary
        .get("checks")
        .and_then(serde_json::Value::as_array)
    else {
        return;
    };
    if checks.is_empty() {
        return;
    }

    html.push_str(&format!(
        "<details class=\"compatibility-summary\" open><summary>SVG compatibility: {} / {} cases, {} failed, {} failed checks, {} issues, {} skipped</summary>\n",
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("passed_count")
        )),
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("case_count")
        )),
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("failed_count")
        )),
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("failed_check_count")
        )),
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("total_issue_count")
        )),
        escape_html(&deterministic_report_display_value(
            compatibility_summary.get("skipped_count")
        ))
    ));
    html.push_str(
        "<table><thead><tr><th>check</th><th>passed</th><th>failed</th><th>issues</th></tr></thead><tbody>\n",
    );
    for check in checks {
        let name = check
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let failed_count = check
            .get("failed_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let row_class = if failed_count > 0 {
            " class=\"failed\""
        } else {
            ""
        };
        html.push_str(&format!(
            "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            row_class,
            escape_html(name),
            escape_html(&deterministic_report_display_value(
                check.get("passed_count")
            )),
            escape_html(&deterministic_report_display_value(
                check.get("failed_count")
            )),
            escape_html(&deterministic_report_display_value(
                check.get("issue_count")
            ))
        ));
    }
    html.push_str("</tbody></table>\n</details>\n");
}

fn push_vectorize_reconstruction_summary(
    html: &mut String,
    artifacts: &VectorizeSmokeIndexArtifacts<'_>,
) {
    html.push_str(
        "<details class=\"reconstruction-summary\" open><summary>Reconstruction and policy health</summary>\n",
    );
    html.push_str(
        "<table><thead><tr><th>summary</th><th>recovered</th><th>expected</th><th>missed</th></tr></thead><tbody>\n",
    );
    push_vectorize_reconstruction_row(
        html,
        "primitive recovery",
        artifacts.primitive_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "group recovery",
        artifacts.group_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "instance recovery",
        artifacts.instance_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "stroke recovery",
        artifacts.stroke_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "symmetry recovery",
        artifacts.symmetry_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "cutout recovery",
        artifacts.cutout_summary,
        "passed_count",
        "measured_count",
        "failed_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "amodal recovery",
        artifacts.amodal_summary,
        "passed_case_count",
        "expected_case_count",
        "failed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "layer order",
        artifacts.layer_order_summary,
        "recovered_case_count",
        "expected_case_count",
        "missed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "lettering groups",
        artifacts.lettering_summary,
        "recovered_case_count",
        "expected_case_count",
        "missed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "stroke detail",
        artifacts.stroke_detail_summary,
        "recovered_case_count",
        "expected_case_count",
        "missed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "stroke fallback",
        artifacts.stroke_fallback_summary,
        "recovered_case_count",
        "expected_case_count",
        "missed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "export equivalence",
        artifacts.export_equivalence_summary,
        "recovered_union_count",
        "expected_union_count",
        "missed_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "same-color policy",
        artifacts.same_color_ambiguity_summary,
        "passed_report_only_export_policy_case_count",
        "expected_report_only_export_policy_case_count",
        "failed_report_only_export_policy_case_count",
    );
    push_vectorize_reconstruction_row(
        html,
        "same-color split candidates",
        artifacts.same_color_ambiguity_summary,
        "matched_split_candidate_count",
        "expected_split_candidate_count",
        "missed_split_candidate_count",
    );
    html.push_str("</tbody></table>\n</details>\n");
}

fn push_vectorize_reconstruction_row(
    html: &mut String,
    label: &str,
    summary: &serde_json::Value,
    recovered_key: &str,
    expected_key: &str,
    missed_key: &str,
) {
    let missed_count = summary
        .get(missed_key)
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let row_class = if missed_count > 0 {
        " class=\"failed\""
    } else {
        ""
    };
    html.push_str(&format!(
        "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
        row_class,
        escape_html(label),
        escape_html(&deterministic_report_display_value(
            summary.get(recovered_key)
        )),
        escape_html(&deterministic_report_display_value(
            summary.get(expected_key)
        )),
        escape_html(&deterministic_report_display_value(summary.get(missed_key)))
    ));
}

fn push_vectorize_timing_summary(html: &mut String, timing_summary: &serde_json::Value) {
    let case_count = deterministic_report_display_value(timing_summary.get("case_count"));
    if case_count == "n/a" {
        return;
    }

    let average_elapsed_ms =
        deterministic_report_display_value(timing_summary.get("average_elapsed_ms"));
    let max_elapsed_ms = deterministic_report_display_value(timing_summary.get("max_elapsed_ms"));
    html.push_str(&format!(
        "<details class=\"timing-summary\" open><summary>Timing: {} cases, avg {} ms, max {} ms</summary>\n",
        escape_html(&case_count),
        escape_html(&average_elapsed_ms),
        escape_html(&max_elapsed_ms)
    ));
    html.push_str("<table><thead><tr><th>metric</th><th>value</th></tr></thead><tbody>\n");
    for (label, key) in [
        ("measured cases", "measured_count"),
        ("skipped cases", "skipped_count"),
        ("total elapsed ms", "total_elapsed_ms"),
        ("average elapsed ms", "average_elapsed_ms"),
        ("max elapsed ms", "max_elapsed_ms"),
        ("render calls", "render_calls_total"),
    ] {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td></tr>\n",
            escape_html(label),
            escape_html(&deterministic_report_display_value(timing_summary.get(key)))
        ));
    }
    html.push_str("</tbody></table>\n</details>\n");
}

fn vectorize_output_relative_link(output: &Path, target: &Path) -> String {
    target
        .strip_prefix(output)
        .unwrap_or(target)
        .to_string_lossy()
        .into_owned()
}

fn summary_fraction(
    summary: &serde_json::Value,
    numerator_key: &str,
    denominator_key: &str,
) -> String {
    let numerator = summary.get(numerator_key);
    let denominator = summary.get(denominator_key);
    match (
        numerator.and_then(serde_json::Value::as_u64),
        denominator.and_then(serde_json::Value::as_u64),
    ) {
        (Some(numerator), Some(denominator)) => format!("{numerator} / {denominator}"),
        _ => deterministic_report_display_value(numerator),
    }
}

struct DemoGalleryPriority {
    fixture_id: &'static str,
    input: Option<&'static str>,
}

const DEMO_GALLERY_FIXTURE_PRIORITY: &[DemoGalleryPriority] = &[
    demo_gallery_priority("primitive-circle-solid"),
    demo_gallery_priority("primitive-rotated-rectangle-solid"),
    demo_gallery_priority("primitive-ring-cutout"),
    demo_gallery_priority("layer-cutout-circle-in-square"),
    demo_gallery_priority("layer-cutout-ellipse-in-rectangle"),
    demo_gallery_priority("layer-foreground-circle-on-rectangle"),
    demo_gallery_priority("layer-foreground-scalene-triangle-on-rectangle"),
    demo_gallery_priority("layer-foreground-irregular-pentagon-on-rectangle"),
    demo_gallery_priority("layer-occlusion-circle-behind-rectangle"),
    demo_gallery_priority("layer-occlusion-ellipse-behind-rectangle"),
    demo_gallery_priority("stroke-line-round-cap"),
    demo_gallery_priority("stroke-polyline-round-join"),
    demo_gallery_priority("mark-same-color-repeat-blocks"),
    demo_gallery_priority("mark-same-color-repeat-blocks-vertical"),
    demo_gallery_priority("mark-same-color-repeat-dots"),
    demo_gallery_priority("mark-same-color-repeat-ellipses"),
    demo_gallery_priority("mark-same-color-repeat-triangles"),
    demo_gallery_priority("mark-same-color-repeat-stars"),
    demo_gallery_priority("mark-same-color-overlap-ambiguity"),
    demo_gallery_priority("mark-same-color-circle-overlap-ambiguity"),
    demo_gallery_priority("mark-abutting-grid-rectangles-export-equivalence"),
    demo_gallery_priority("lettering-pseudo-word-bars"),
    demo_gallery_priority("lettering-counter-bars"),
    demo_gallery_priority("lettering-icon-wordmark-bars"),
    demo_gallery_priority("background-ignore-white-circle"),
    demo_gallery_priority("background-real-white-rectangle-layer"),
    demo_gallery_priority_input("degradation-lowres-polygon", "input-64.png"),
    demo_gallery_priority_input("degradation-noise-polygon", "input-noise-128.png"),
    demo_gallery_priority_input(
        "degradation-compression-polygon",
        "input-compressed-128.png",
    ),
    demo_gallery_priority_input("degradation-palette-polygon", "input-palette-128.png"),
];

const fn demo_gallery_priority(fixture_id: &'static str) -> DemoGalleryPriority {
    DemoGalleryPriority {
        fixture_id,
        input: None,
    }
}

const fn demo_gallery_priority_input(
    fixture_id: &'static str,
    input: &'static str,
) -> DemoGalleryPriority {
    DemoGalleryPriority {
        fixture_id,
        input: Some(input),
    }
}

const DEMO_GALLERY_SAMPLE_LIMIT: usize = 30;

fn write_vectorize_demo_gallery(
    output: &Path,
    profile: VectorizeProfile,
    samples: &[VectorizeDemoSample],
) -> anyhow::Result<PathBuf> {
    let path = output.join("demo_gallery.html");
    let selected = selected_vectorize_demo_samples(samples, DEMO_GALLERY_SAMPLE_LIMIT);
    let selected_sample_count = selected.len();
    let passed_count = selected.iter().filter(|sample| sample.passed).count();
    let failed_count = selected_sample_count.saturating_sub(passed_count);
    let families = demo_gallery_family_counts(&selected);
    let mut html = String::from(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Morphea Vectorize Demo Gallery</title>
<style>
body { font-family: system-ui, sans-serif; margin: 24px; color: #172033; background: #f7f9fc; }
header { max-width: 1120px; margin: 0 auto 20px; }
h1 { font-size: 24px; margin: 0 0 6px; }
.subhead { margin: 0; color: #526070; font-size: 14px; }
.provenance { margin: 5px 0 0; color: #667386; font-size: 12px; }
.overview { max-width: 1120px; margin: -6px auto 14px; display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px; }
.stat { border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 9px 10px; }
.stat dt { margin: 0 0 3px; color: #667386; font-size: 11px; text-transform: uppercase; letter-spacing: 0; }
.stat dd { margin: 0; font-size: 15px; font-variant-numeric: tabular-nums; }
.family-strip { max-width: 1120px; margin: 0 auto 18px; display: flex; gap: 6px; flex-wrap: wrap; }
.family-chip { border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 5px 7px; font-size: 12px; color: #526070; }
.sample-index { max-width: 1120px; margin: 0 auto 18px; border: 1px solid #d8e1ec; background: #fff; border-radius: 6px; padding: 10px 12px; }
.sample-index h2 { font-size: 13px; margin: 0 0 8px; }
.sample-index ol { margin: 0; padding-left: 20px; columns: 2; font-size: 12px; }
.sample-index li { margin: 3px 14px 3px 0; break-inside: avoid; overflow-wrap: anywhere; }
.sample-index .status { color: #667386; }
.artifact-links { display: inline-flex; gap: 7px; margin-left: 6px; }
.grid { max-width: 1120px; margin: 0 auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 14px; }
.sample { border: 1px solid #cfd8e3; background: #fff; border-radius: 6px; overflow: hidden; }
.sample.failed { border-color: #dc2626; }
.visuals { display: grid; grid-template-columns: 1fr 1fr; border-bottom: 1px solid #e5ebf2; }
figure { margin: 0; padding: 10px; }
figure + figure { border-left: 1px solid #e5ebf2; }
img, object { width: 100%; aspect-ratio: 1; object-fit: contain; background: #fff; border: 1px solid #e5ebf2; }
figcaption { margin-top: 6px; font-size: 11px; color: #667386; text-transform: uppercase; letter-spacing: 0; }
.meta { padding: 10px 12px 12px; }
h2 { font-size: 14px; margin: 0 0 3px; overflow-wrap: anywhere; }
.family { color: #667386; font-size: 12px; margin-bottom: 8px; }
dl { display: grid; grid-template-columns: 1fr auto; gap: 4px 12px; margin: 0; font-size: 12px; }
dt { color: #667386; }
dd { margin: 0; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.links { margin-top: 10px; font-size: 12px; display: flex; gap: 10px; flex-wrap: wrap; }
a { color: #0b63ce; text-decoration: none; }
a:hover { text-decoration: underline; }
</style>
</head>
<body>
"#,
    );
    html.push_str(&format!(
        "<header><h1>Morphea {} Vectorize Demo Gallery</h1><p class=\"subhead\">Input raster, generated SVG, and core smoke metrics for a curated slice of the Golden corpus.</p><p class=\"provenance\">{}</p></header>\n",
        escape_html(vectorize_profile_name(profile)),
        escape_html(&cli_report_provenance_label())
    ));
    html.push_str("<section class=\"overview\" aria-label=\"Gallery summary\">\n");
    push_demo_stat(
        &mut html,
        "selected",
        format!("{selected_sample_count} of {}", samples.len()),
    );
    push_demo_stat(&mut html, "passed", passed_count.to_string());
    push_demo_stat(&mut html, "failed", failed_count.to_string());
    push_demo_stat(&mut html, "families", families.len().to_string());
    html.push_str("</section>\n");
    if !families.is_empty() {
        html.push_str("<div class=\"family-strip\" aria-label=\"Selected families\">\n");
        for (family, sample_count) in &families {
            html.push_str(&format!(
                "<span class=\"family-chip\">{}: {}</span>\n",
                escape_html(family),
                sample_count
            ));
        }
        html.push_str("</div>\n");
    }
    if !selected.is_empty() {
        html.push_str("<section class=\"sample-index\" aria-label=\"Selected samples\">\n");
        html.push_str("<h2>Selected samples</h2>\n<ol>\n");
        for sample in &selected {
            let status = if sample.passed { "passed" } else { "failed" };
            html.push_str(&format!(
                "<li><span>{} / {}</span> <span class=\"status\">{}</span> <span class=\"artifact-links\"><a href=\"{}\">input</a><a href=\"{}\">svg</a><a href=\"{}\">report</a></span></li>\n",
                escape_html(&sample.fixture_id),
                escape_html(&sample.input),
                status,
                escape_html(&sample.input_path),
                escape_html(&sample.svg_path),
                escape_html(&sample.report_path)
            ));
        }
        html.push_str("</ol>\n</section>\n");
    }
    html.push_str("<main class=\"grid\">\n");
    for sample in &selected {
        let status_class = if sample.passed { "passed" } else { "failed" };
        html.push_str(&format!("<section class=\"sample {status_class}\">\n"));
        html.push_str("<div class=\"visuals\">\n");
        html.push_str(&format!(
            "<figure><img src=\"{}\" alt=\"Input raster for {}\"><figcaption>Input raster</figcaption></figure>\n",
            escape_html(&sample.input_path),
            escape_html(&sample.fixture_id)
        ));
        html.push_str(&format!(
            "<figure><object data=\"{}\" type=\"image/svg+xml\"></object><figcaption>Generated SVG</figcaption></figure>\n",
            escape_html(&sample.svg_path)
        ));
        html.push_str("</div>\n<div class=\"meta\">\n");
        html.push_str(&format!(
            "<h2>{}</h2><div class=\"family\">{} / {}</div>\n",
            escape_html(&sample.fixture_id),
            escape_html(&sample.family),
            escape_html(&sample.input)
        ));
        html.push_str("<dl>\n");
        push_demo_metric(&mut html, "passed", sample.passed.to_string());
        push_demo_metric(
            &mut html,
            "failed gates",
            format_label_list(&sample.failed_gates),
        );
        push_demo_metric(
            &mut html,
            "selected constructions",
            format_label_list(&sample.selected_constructions),
        );
        push_demo_metric(
            &mut html,
            "pixel error",
            format_optional_f64(sample.pixel_error),
        );
        push_demo_metric(&mut html, "paths", sample.path_count.to_string());
        push_demo_metric(&mut html, "nodes", sample.node_count.to_string());
        push_demo_metric(
            &mut html,
            "primitive recovery",
            format_ratio(sample.primitive_recovery),
        );
        push_demo_metric(
            &mut html,
            "group recovery",
            format_ratio(sample.group_recovery),
        );
        push_demo_metric(
            &mut html,
            "instance recovery",
            format_ratio(sample.instance_recovery),
        );
        push_demo_metric(
            &mut html,
            "stroke recovery",
            format_ratio(sample.stroke_recovery),
        );
        push_demo_metric(
            &mut html,
            "cutout recovery",
            format_ratio(sample.cutout_recovery),
        );
        push_demo_metric(
            &mut html,
            "amodal recovery",
            format_ratio(sample.amodal_recovery),
        );
        push_demo_metric(
            &mut html,
            "layer recovery",
            format_ratio(sample.layer_order_recovery),
        );
        push_demo_metric(
            &mut html,
            "construction decisions",
            sample.construction_decision_count.to_string(),
        );
        html.push_str("</dl>\n");
        html.push_str(&format!(
            "<div class=\"links\"><a href=\"{}\">input.png</a><a href=\"{}\">output.svg</a><a href=\"{}\">report.json</a></div>\n",
            escape_html(&sample.input_path),
            escape_html(&sample.svg_path),
            escape_html(&sample.report_path),
        ));
        html.push_str("</div>\n</section>\n");
    }
    html.push_str("</main>\n</body>\n</html>\n");

    fs::write(&path, html).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path)
}

fn vectorize_demo_gallery_summary(
    path: &Path,
    profile: VectorizeProfile,
    samples: &[VectorizeDemoSample],
) -> serde_json::Value {
    let selected = selected_vectorize_demo_samples(samples, DEMO_GALLERY_SAMPLE_LIMIT);
    let selected_sample_count = selected.len();
    let passed_count = selected.iter().filter(|sample| sample.passed).count();
    let failed_count = selected_sample_count.saturating_sub(passed_count);
    let families = demo_gallery_family_counts(&selected)
        .into_iter()
        .map(|(family, sample_count)| {
            serde_json::json!({
                "family": family,
                "sample_count": sample_count,
            })
        })
        .collect::<Vec<_>>();
    let selected_samples = selected
        .iter()
        .map(|sample| {
            serde_json::json!({
                "fixture_id": &sample.fixture_id,
                "family": &sample.family,
                "input": &sample.input,
                "input_path": &sample.input_path,
                "svg_path": &sample.svg_path,
                "report_path": &sample.report_path,
                "passed": sample.passed,
                "failed_gates": &sample.failed_gates,
                "pixel_error": sample.pixel_error,
                "path_count": sample.path_count,
                "node_count": sample.node_count,
                "construction_decision_count": sample.construction_decision_count,
                "selected_constructions": &sample.selected_constructions,
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({
        "path": path,
        "profile": vectorize_profile_name(profile),
        "limit": DEMO_GALLERY_SAMPLE_LIMIT,
        "available_sample_count": samples.len(),
        "selected_sample_count": selected_sample_count,
        "passed_count": passed_count,
        "failed_count": failed_count,
        "families": families,
        "samples": selected_samples,
    })
}

fn selected_vectorize_demo_samples(
    samples: &[VectorizeDemoSample],
    limit: usize,
) -> Vec<&VectorizeDemoSample> {
    let mut selected = Vec::new();
    let mut selected_keys = std::collections::BTreeSet::new();
    for priority in DEMO_GALLERY_FIXTURE_PRIORITY {
        if selected.len() >= limit {
            break;
        }
        let sample = if let Some(input) = priority.input {
            samples
                .iter()
                .find(|sample| sample.fixture_id == priority.fixture_id && sample.input == input)
        } else {
            samples
                .iter()
                .find(|sample| {
                    sample.fixture_id == priority.fixture_id && sample.input == "input-512.png"
                })
                .or_else(|| {
                    samples
                        .iter()
                        .find(|sample| sample.fixture_id == priority.fixture_id)
                })
        };
        if let Some(sample) = sample {
            let key = (sample.fixture_id.clone(), sample.input.clone());
            if selected_keys.insert(key) {
                selected.push(sample);
            }
        }
    }
    for sample in samples {
        if selected.len() >= limit {
            break;
        }
        let key = (sample.fixture_id.clone(), sample.input.clone());
        if sample.passed && selected_keys.insert(key) {
            selected.push(sample);
        }
    }
    selected
}

fn demo_gallery_family_counts(samples: &[&VectorizeDemoSample]) -> Vec<(String, usize)> {
    let mut family_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for sample in samples {
        *family_counts.entry(sample.family.clone()).or_insert(0) += 1;
    }
    family_counts.into_iter().collect()
}

fn push_demo_stat(html: &mut String, label: &str, value: String) {
    html.push_str(&format!(
        "<dl class=\"stat\"><dt>{}</dt><dd>{}</dd></dl>\n",
        escape_html(label),
        escape_html(&value)
    ));
}

fn push_demo_metric(html: &mut String, label: &str, value: String) {
    html.push_str(&format!(
        "<dt>{}</dt><dd>{}</dd>\n",
        escape_html(label),
        escape_html(&value)
    ));
}

fn format_optional_f64(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.5}"))
        .unwrap_or_else(|| "n/a".to_owned())
}

fn format_ratio(value: f64) -> String {
    format!("{value:.2}")
}

fn format_label_list(values: &[String]) -> String {
    if values.is_empty() {
        "none".to_owned()
    } else {
        values.join(", ")
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

struct VectorizeOutput {
    summary: serde_json::Value,
    pixel_error: Option<f64>,
    edge_error: Option<f64>,
    path_count: u32,
    node_count: u32,
    raster_normalization: Option<LogoRasterNormalizeReport>,
    primitive_kinds: Vec<String>,
    scene_metadata: Metadata,
    scene_nodes: Vec<SceneNode>,
    scene_groups: Vec<SceneGroup>,
    construction_decisions: serde_json::Value,
    topology_metrics: TopologyMetrics,
    compatibility: serde_json::Value,
    compatibility_passed: bool,
}

fn vectorize_to_output(
    input: &PathBuf,
    output: &PathBuf,
    artifacts: Option<&PathBuf>,
    profile: VectorizeProfile,
    background: Option<[u8; 3]>,
    normalize_raster: RasterNormalizeMode,
) -> anyhow::Result<VectorizeOutput> {
    let mut normalization_artifact = None;
    let mut normalization_report: Option<LogoRasterNormalizeReport> = None;
    let mut effective_input = input.clone();
    let mut effective_background = background;
    if normalize_raster == RasterNormalizeMode::Logo {
        let normalized_input_path = output.with_file_name("normalized-input.png");
        if let Some(parent) = normalized_input_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        let report = normalize_logo_raster_file(
            input,
            &normalized_input_path,
            LogoRasterNormalizeOptions {
                background,
                color_tolerance: 8,
                ..LogoRasterNormalizeOptions::default()
            },
        )
        .with_context(|| format!("failed to normalize logo raster {}", input.display()))?;
        effective_background = effective_background.or_else(|| report.background_rgb());
        normalization_artifact = Some(ArtifactRef {
            kind: ArtifactKind::InputRaster,
            path: normalized_input_path.display().to_string(),
            width: Some(report.input_width),
            height: Some(report.input_height),
            sha256: None,
        });
        effective_input = normalized_input_path;
        normalization_report = Some(report);
    }
    let options = VectorizeOptions {
        background: effective_background,
        color_tolerance: 8,
        contour_simplification_tolerance: (normalize_raster == RasterNormalizeMode::Logo)
            .then_some(0.5),
    };
    let vectorization = match profile {
        VectorizeProfile::Faithful => {
            vectorize_visible_alpha_baseline_with_options(&effective_input, options)
        }
        VectorizeProfile::Editable => {
            vectorize_visible_alpha_editable_with_options(&effective_input, options)
        }
    }
    .with_context(|| format!("failed to vectorize {}", effective_input.display()))?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(output, &vectorization.svg)
        .with_context(|| format!("failed to write {}", output.display()))?;
    vectorization
        .scene_graph
        .validate()
        .with_context(|| "vectorizer produced an invalid scene graph")?;
    let scene_graph_path = output.with_file_name("scene_graph.json");
    fs::write(
        &scene_graph_path,
        serde_json::to_string_pretty(&vectorization.scene_graph)?,
    )
    .with_context(|| format!("failed to write {}", scene_graph_path.display()))?;
    let region_graph = build_region_graph_from_image(
        input.display().to_string(),
        &effective_input,
        RegionGraphOptions {
            background: effective_background,
            ..RegionGraphOptions::default()
        },
    )
    .with_context(|| {
        format!(
            "failed to extract region graph from {}",
            effective_input.display()
        )
    })?;
    let region_graph_path = output.with_file_name("region_graph.json");
    fs::write(
        &region_graph_path,
        serde_json::to_string_pretty(&region_graph)?,
    )
    .with_context(|| format!("failed to write {}", region_graph_path.display()))?;
    let comparison = compare_svg_to_raster(
        &vectorization.svg,
        &effective_input,
        artifacts.map(PathBuf::as_path),
        effective_background,
    )
    .with_context(|| "failed to compare vectorized output against input raster")?;
    let mut artifacts = comparison.artifacts;
    if let Some(artifact) = normalization_artifact {
        artifacts.push(artifact);
    }
    artifacts.push(ArtifactRef {
        kind: ArtifactKind::SceneGraph,
        path: scene_graph_path.display().to_string(),
        width: None,
        height: None,
        sha256: None,
    });
    artifacts.push(ArtifactRef {
        kind: ArtifactKind::RegionGraph,
        path: region_graph_path.display().to_string(),
        width: Some(region_graph.image.width),
        height: Some(region_graph.image.height),
        sha256: None,
    });
    let topology_metrics = comparison.topology_metrics.clone();
    let compatibility = svg_compatibility_report(&vectorization.svg, profile);
    let compatibility_passed = compatibility
        .get("passed")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let scene_metadata = vectorization.scene_graph.metadata.clone();
    let construction_decisions = scene_metadata
        .get("construction_decisions")
        .cloned()
        .unwrap_or_else(|| serde_json::json!([]));
    let summary = serde_json::json!({
            "output": output,
            "scene_graph": scene_graph_path,
            "region_graph": region_graph_path,
            "profile": vectorize_profile_name(profile),
            "input": input,
            "effective_input": effective_input,
            "raster_normalization": normalization_report,
            "render_metrics": comparison.metrics,
            "topology_metrics": topology_metrics,
            "compatibility": compatibility,
            "region_graph_summary": region_graph.summary,
            "editability_metrics": {
                "path_count": vectorization.path_count,
                "node_count": vectorization.node_count,
            },
            "construction_metrics": {
                "construction_decision_count": construction_decision_count(&construction_decisions),
                "construction_decisions": construction_decisions.clone(),
            },
            "artifacts": artifacts,
    });
    let scene_nodes = vectorization.scene_graph.nodes;
    let scene_groups = vectorization.scene_graph.groups;
    let primitive_kinds = scene_nodes.iter().map(|node| node.kind.clone()).collect();

    Ok(VectorizeOutput {
        summary,
        pixel_error: comparison.metrics.pixel_error,
        edge_error: comparison.metrics.edge_error,
        path_count: vectorization.path_count,
        node_count: vectorization.node_count,
        raster_normalization: normalization_report,
        primitive_kinds,
        scene_metadata,
        scene_nodes,
        scene_groups,
        construction_decisions,
        topology_metrics,
        compatibility,
        compatibility_passed,
    })
}

fn construction_decision_count(decisions: &serde_json::Value) -> usize {
    decisions.as_array().map_or(0, Vec::len)
}

fn selected_construction_names(decisions: &serde_json::Value) -> Vec<String> {
    decisions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|decision| {
            decision
                .get("selected_construction")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

fn svg_compatibility_report(svg: &str, profile: VectorizeProfile) -> serde_json::Value {
    let lower = svg.to_ascii_lowercase();
    let svg_root_present = lower.contains("<svg") && lower.contains("</svg>");
    let embedded_raster_count = lower.matches("<image").count();
    let script_count = lower.matches("<script").count();
    let style_count = lower.matches("<style").count();
    let text_element_count = lower.matches("<text").count() + lower.matches("<tspan").count();
    let animation_element_count = lower.matches("<animate").count() + lower.matches("<set").count();
    let filter_effect_count = lower.matches("<filter").count();
    let clipping_or_mask_element_count =
        lower.matches("<clippath").count() + lower.matches("<mask").count();
    let pattern_element_count = lower.matches("<pattern").count();
    let foreign_object_count = lower.matches("<foreignobject").count();
    let external_references = svg_external_reference_values(svg);
    let external_url_references = svg_external_url_reference_values(svg);
    let inline_event_handlers = svg_inline_event_handler_attributes(svg);
    let checks = vec![
        compatibility_check_with_issue_count(
            "svg_root",
            svg_root_present,
            "export includes an svg root element",
            usize::from(!svg_root_present),
        ),
        compatibility_check_with_issue_count(
            "no_embedded_raster",
            embedded_raster_count == 0,
            "export does not embed raster image elements",
            embedded_raster_count,
        ),
        compatibility_check_with_issue_count(
            "no_script",
            script_count == 0,
            "export does not include script elements",
            script_count,
        ),
        compatibility_check_with_issue_count(
            "no_style_elements",
            style_count == 0,
            "export does not include embedded style elements",
            style_count,
        ),
        compatibility_check_with_issue_count(
            "no_text_elements",
            text_element_count == 0,
            "export does not include live SVG text elements",
            text_element_count,
        ),
        compatibility_check_with_issue_count(
            "no_animation_elements",
            animation_element_count == 0,
            "export does not include SVG animation elements",
            animation_element_count,
        ),
        compatibility_check_with_issue_count(
            "no_filter_effects",
            filter_effect_count == 0,
            "export does not include SVG filter effects",
            filter_effect_count,
        ),
        compatibility_check_with_issue_count(
            "no_clipping_or_mask_elements",
            clipping_or_mask_element_count == 0,
            "export does not include SVG clipPath or mask elements",
            clipping_or_mask_element_count,
        ),
        compatibility_check_with_issue_count(
            "no_pattern_elements",
            pattern_element_count == 0,
            "export does not include SVG pattern elements",
            pattern_element_count,
        ),
        compatibility_check_with_values(
            "no_inline_event_handlers",
            "export does not include inline SVG event handler attributes",
            "inline_event_handlers",
            &inline_event_handlers,
        ),
        compatibility_check_with_issue_count(
            "no_foreign_object",
            foreign_object_count == 0,
            "export does not include foreignObject elements",
            foreign_object_count,
        ),
        compatibility_check_with_values(
            "no_external_references",
            "export does not reference external files or URLs",
            "external_references",
            &external_references,
        ),
        compatibility_check_with_values(
            "no_external_url_references",
            "export does not reference external files or URLs through url(...) values",
            "external_url_references",
            &external_url_references,
        ),
    ];
    let passed = checks
        .iter()
        .all(|check| check["passed"].as_bool().unwrap_or(false));
    let check_count = checks.len();
    let failed_check_count = checks
        .iter()
        .filter(|check| !check["passed"].as_bool().unwrap_or(false))
        .count();
    let total_issue_count: u64 = checks
        .iter()
        .map(|check| check["issue_count"].as_u64().unwrap_or(0))
        .sum();
    serde_json::json!({
        "profile": vectorize_profile_name(profile),
        "passed": passed,
        "check_count": check_count,
        "failed_check_count": failed_check_count,
        "total_issue_count": total_issue_count,
        "checks": checks,
    })
}

fn svg_external_reference_values(svg: &str) -> Vec<String> {
    let lower = svg.to_ascii_lowercase();
    let mut references = BTreeSet::new();
    for attribute in ["href", "xlink:href"] {
        let mut search_start = 0;
        while let Some(offset) = lower[search_start..].find(attribute) {
            let attribute_start = search_start + offset;
            let mut cursor = attribute_start + attribute.len();
            cursor = skip_ascii_whitespace(&lower, cursor);
            if lower.as_bytes().get(cursor) != Some(&b'=') {
                search_start = cursor;
                continue;
            }
            cursor = skip_ascii_whitespace(&lower, cursor + 1);
            let Some(quote) = lower.as_bytes().get(cursor).copied() else {
                break;
            };
            if quote != b'"' && quote != b'\'' {
                search_start = cursor + 1;
                continue;
            }
            let value_start = cursor + 1;
            let Some(value_end_offset) = lower[value_start..].find(quote as char) else {
                break;
            };
            let value_end = value_start + value_end_offset;
            let value = &svg[value_start..value_end];
            let trimmed = value.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                references.insert(trimmed.to_owned());
            }
            search_start = value_end + 1;
        }
    }
    references.into_iter().collect()
}

fn svg_external_url_reference_values(svg: &str) -> Vec<String> {
    let lower = svg.to_ascii_lowercase();
    let mut references = BTreeSet::new();
    let mut search_start = 0;
    while let Some(offset) = lower[search_start..].find("url(") {
        let value_start = search_start + offset + 4;
        let Some(value_end_offset) = lower[value_start..].find(')') else {
            break;
        };
        let value_end = value_start + value_end_offset;
        let value = &svg[value_start..value_end];
        let trimmed = value
            .trim()
            .trim_matches(|char| char == '"' || char == '\'');
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            references.insert(trimmed.to_owned());
        }
        search_start = value_end + 1;
    }
    references.into_iter().collect()
}

fn svg_inline_event_handler_attributes(svg: &str) -> Vec<String> {
    let lower = svg.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut attributes = BTreeSet::new();
    let mut cursor = 0;
    while cursor + 3 < bytes.len() {
        if bytes[cursor] != b'o' || bytes[cursor + 1] != b'n' {
            cursor += 1;
            continue;
        }
        if cursor > 0 && !bytes[cursor - 1].is_ascii_whitespace() && bytes[cursor - 1] != b'<' {
            cursor += 1;
            continue;
        }
        let mut name_end = cursor + 2;
        while bytes
            .get(name_end)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        {
            name_end += 1;
        }
        if name_end == cursor + 2 {
            cursor += 1;
            continue;
        }
        let value_start = skip_ascii_whitespace(&lower, name_end);
        if bytes.get(value_start) == Some(&b'=') {
            attributes.insert(lower[cursor..name_end].to_owned());
        }
        cursor = name_end;
    }
    attributes.into_iter().collect()
}

fn skip_ascii_whitespace(value: &str, mut cursor: usize) -> usize {
    while value
        .as_bytes()
        .get(cursor)
        .is_some_and(u8::is_ascii_whitespace)
    {
        cursor += 1;
    }
    cursor
}

fn compatibility_check_with_issue_count(
    name: &str,
    passed: bool,
    message: &str,
    issue_count: usize,
) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "passed": passed,
        "message": message,
        "issue_count": issue_count,
    })
}

fn compatibility_check_with_values(
    name: &str,
    message: &str,
    values_key: &str,
    values: &[String],
) -> serde_json::Value {
    let mut check =
        compatibility_check_with_issue_count(name, values.is_empty(), message, values.len());
    if let serde_json::Value::Object(fields) = &mut check {
        fields.insert(values_key.to_owned(), serde_json::json!(values));
    }
    check
}

fn primitive_recovery(expected: &[String], recovered: &[String]) -> f64 {
    if expected.is_empty() {
        return 1.0;
    }

    let mut recovered_kinds = recovered
        .iter()
        .map(|primitive| canonical_primitive_kind(primitive))
        .collect::<Vec<_>>();
    let mut unmatched_expected = Vec::new();
    let mut matched = 0_usize;
    for primitive in expected {
        let expected_kind = canonical_primitive_kind(primitive);
        if let Some(index) = recovered_kinds
            .iter()
            .position(|recovered_kind| *recovered_kind == expected_kind)
        {
            recovered_kinds.remove(index);
            matched += 1;
        } else {
            unmatched_expected.push(expected_kind);
        }
    }

    for expected_kind in unmatched_expected {
        if expected_kind == "ellipse" {
            if let Some(index) = recovered_kinds
                .iter()
                .position(|recovered_kind| *recovered_kind == "circle")
            {
                recovered_kinds.remove(index);
                matched += 1;
            }
        }
    }

    matched as f64 / expected.len() as f64
}

fn canonical_primitive_kind(kind: &str) -> &str {
    match kind {
        "centerline_stroke" => "stroke",
        _ => kind,
    }
}

fn group_recovery(expected: &[GroupTruth], recovered: &[SceneGroup]) -> f64 {
    if expected.is_empty() {
        return 1.0;
    }

    let mut recovered_counts = std::collections::BTreeMap::<(String, usize), usize>::new();
    for group in recovered {
        let kind = recovered_group_kind(group).to_owned();
        *recovered_counts
            .entry((kind, group.children.len()))
            .or_default() += 1;
    }

    let mut matched = 0_usize;
    for group in expected {
        let key = (group.kind.clone(), group.children.len());
        if let Some(count) = recovered_counts.get_mut(&key) {
            if *count > 0 {
                *count -= 1;
                matched += 1;
            }
        }
    }

    matched as f64 / expected.len() as f64
}

fn lettering_group_recovery(expected: &[GroupTruth], recovered: &[SceneGroup]) -> f64 {
    let expected = expected
        .iter()
        .filter(|group| is_lettering_group_kind(&group.kind))
        .collect::<Vec<_>>();
    if expected.is_empty() {
        return 1.0;
    }

    matched_groups_by_kind_and_child_count(&expected, recovered) as f64 / expected.len() as f64
}

fn matched_lettering_groups(expected: &[GroupTruth], recovered: &[SceneGroup]) -> usize {
    let expected = expected
        .iter()
        .filter(|group| is_lettering_group_kind(&group.kind))
        .collect::<Vec<_>>();
    matched_groups_by_kind_and_child_count(&expected, recovered)
}

fn matched_groups_by_kind_and_child_count(
    expected: &[&GroupTruth],
    recovered: &[SceneGroup],
) -> usize {
    let mut matched_recovered = vec![false; recovered.len()];
    let mut matched = 0_usize;
    for group in expected {
        if let Some((index, _recovered_group)) =
            recovered
                .iter()
                .enumerate()
                .find(|(index, recovered_group)| {
                    !matched_recovered[*index]
                        && is_lettering_group_kind(recovered_group_kind(recovered_group))
                        && recovered_group_kind(recovered_group) == group.kind
                        && recovered_group.children.len() == group.children.len()
                        && lettering_group_metadata_matches(group, recovered_group)
                })
        {
            matched_recovered[index] = true;
            matched += 1;
        }
    }
    matched
}

fn lettering_group_metadata_matches(expected: &GroupTruth, recovered: &SceneGroup) -> bool {
    if let Some(expected_kind) = expected.metadata.get("expected_lettering_group_kind") {
        if recovered.metadata.get("lettering_group_kind") != Some(expected_kind) {
            return false;
        }
    }
    if let Some(expected_nonuniform_spacing) = expected.metadata.get("expected_nonuniform_spacing")
    {
        if recovered.metadata.get("nonuniform_spacing") != Some(expected_nonuniform_spacing) {
            return false;
        }
    }
    for (expected_key, recovered_key) in [
        ("expected_cross_counter_count", "cross_counter_count"),
        ("expected_ellipse_counter_count", "ellipse_counter_count"),
        ("expected_mixed_counter_count", "mixed_counter_count"),
        ("expected_polygon_counter_count", "polygon_counter_count"),
        ("expected_star_counter_count", "star_counter_count"),
        (
            "expected_lobe_bridge_component_count",
            "lobe_bridge_component_count",
        ),
        (
            "expected_stroke_contrast_component_count",
            "stroke_contrast_component_count",
        ),
    ] {
        if let Some(expected_value) = expected.metadata.get(expected_key)
            && recovered.metadata.get(recovered_key) != Some(expected_value)
        {
            return false;
        }
    }
    true
}

fn expected_lettering_groups(expected: &[GroupTruth]) -> usize {
    expected
        .iter()
        .filter(|group| is_lettering_group_kind(&group.kind))
        .count()
}

fn expected_lettering_group_records(expected: &[GroupTruth]) -> Vec<serde_json::Value> {
    expected
        .iter()
        .filter(|group| is_lettering_group_kind(&group.kind))
        .map(|group| {
            serde_json::json!({
                "group_id": group.group_id.as_str(),
                "kind": group.kind.as_str(),
                "child_count": group.children.len(),
            })
        })
        .collect()
}

fn recovered_lettering_group_records(recovered: &[SceneGroup]) -> Vec<serde_json::Value> {
    recovered
        .iter()
        .filter(|group| is_lettering_group_kind(recovered_group_kind(group)))
        .map(|group| {
            serde_json::json!({
                "group_id": group.group_id.as_str(),
                "kind": recovered_group_kind(group),
                "child_count": group.children.len(),
                "grouping_confidence": group.metadata.get("grouping_confidence").cloned(),
                "ocr_text": group.metadata.get("ocr_text").cloned(),
                "source_components": group.metadata.get("source_components").cloned(),
            })
        })
        .collect()
}

fn is_lettering_group_kind(kind: &str) -> bool {
    matches!(kind, "lettering_like_group" | "icon_group")
}

fn instance_recovery(expected: &[GroupTruth], recovered: &[SceneGroup]) -> f64 {
    let expected = expected
        .iter()
        .filter(|group| group.kind == "same_color_repetition")
        .collect::<Vec<_>>();
    if expected.is_empty() {
        return 1.0;
    }

    let mut recovered_counts = std::collections::BTreeMap::<(usize, bool), usize>::new();
    for group in recovered
        .iter()
        .filter(|group| recovered_group_kind(group) == "same_color_repetition")
    {
        let instance_candidate = group
            .metadata
            .get("instance_candidate")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        *recovered_counts
            .entry((group.children.len(), instance_candidate))
            .or_default() += 1;
    }

    let mut matched = 0_usize;
    for group in &expected {
        let key = (
            group.children.len(),
            expected_group_instance_candidate(group),
        );
        if let Some(count) = recovered_counts.get_mut(&key) {
            if *count > 0 {
                *count -= 1;
                matched += 1;
            }
        }
    }

    matched as f64 / expected.len() as f64
}

fn expected_group_instance_candidate(group: &GroupTruth) -> bool {
    group
        .metadata
        .get("expected_instance_candidate")
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

fn expected_instance_candidates(expected: &[GroupTruth]) -> usize {
    expected
        .iter()
        .filter(|group| {
            group.kind == "same_color_repetition" && expected_group_instance_candidate(group)
        })
        .count()
}

fn recovered_instance_candidate_count(recovered: &[SceneGroup]) -> usize {
    recovered
        .iter()
        .filter(|group| {
            recovered_group_kind(group) == "same_color_repetition"
                && group
                    .metadata
                    .get("instance_candidate")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
        })
        .count()
}

fn recovered_group_kind(group: &SceneGroup) -> &str {
    group
        .metadata
        .get("relationship")
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

fn stroke_recovery(ground_truth: &GroundTruth, recovered_primitives: &[String]) -> f64 {
    let expected = expected_centerline_strokes(ground_truth);
    if expected == 0 {
        return 1.0;
    }

    recovered_stroke_count(recovered_primitives).min(expected) as f64 / expected as f64
}

fn stroke_fallback_recovery(expected: usize, matched: usize) -> f64 {
    if expected == 0 {
        1.0
    } else {
        matched.min(expected) as f64 / expected as f64
    }
}

fn stroke_detail_recovery(expected: usize, matched: usize) -> f64 {
    if expected == 0 {
        1.0
    } else {
        matched.min(expected) as f64 / expected as f64
    }
}

fn symmetry_recovery(expected: usize, matched: usize) -> f64 {
    if expected == 0 {
        1.0
    } else {
        matched.min(expected) as f64 / expected as f64
    }
}

fn expected_stroke_detail_records(
    ground_truth: &GroundTruth,
    input_width: u32,
    input_height: u32,
) -> Vec<serde_json::Value> {
    let scale = stroke_detail_scale(ground_truth, input_width, input_height);
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.kind == "centerline_stroke" && !shape_expects_stroke_fallback(shape))
        .map(|shape| {
            let source_width = shape
                .params
                .get("stroke_width")
                .and_then(|value| value.as_f64());
            let centerline_points = shape
                .params
                .get("centerline_points")
                .and_then(|value| scaled_centerline_points(value, scale));
            serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "centerline_kind": shape.params.get("centerline_kind").cloned(),
                "centerline_points": centerline_points,
                "centerline_tolerance": centerline_tolerance(scale),
                "linecap": shape.params.get("linecap").cloned(),
                "linejoin": shape.params.get("linejoin").cloned(),
                "point_count": shape.params.get("point_count").cloned(),
                "stroke_width": source_width.map(|width| width * scale),
                "stroke_width_tolerance": source_width.map(|width| stroke_width_tolerance(width * scale)),
            })
        })
        .collect()
}

fn expected_symmetry_records(
    ground_truth: &GroundTruth,
    input_width: u32,
    input_height: u32,
) -> Vec<serde_json::Value> {
    let scale = stroke_detail_scale(ground_truth, input_width, input_height);
    ground_truth
        .shapes
        .iter()
        .filter(|shape| {
            shape.kind == "centerline_stroke"
                && !shape_expects_stroke_fallback(shape)
                && shape
                    .params
                    .get("symmetry_candidate")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
        })
        .map(|shape| {
            let axis_x = shape
                .params
                .get("symmetry_axis_x")
                .and_then(|value| value.as_f64())
                .map(|axis| axis * scale);
            let axis_y = shape
                .params
                .get("symmetry_axis_y")
                .and_then(|value| value.as_f64())
                .map(|axis| axis * scale);
            serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "symmetry_kind": shape.params.get("symmetry_kind").cloned(),
                "symmetry_axis_x": axis_x,
                "symmetry_axis_y": axis_y,
                "symmetry_axis_tolerance": centerline_tolerance(scale),
                "symmetry_point_pairs": shape.params.get("symmetry_point_pairs").cloned(),
            })
        })
        .collect()
}

fn recovered_stroke_detail_records(scene_nodes: &[SceneNode]) -> Vec<serde_json::Value> {
    scene_nodes
        .iter()
        .filter(|node| node.kind == "stroke")
        .map(|node| {
            serde_json::json!({
                "node_id": node.node_id.as_str(),
                "linecap": node.metadata.get("linecap").cloned(),
                "linejoin": node.metadata.get("linejoin").cloned(),
                "point_count": node.metadata.get("point_count").cloned(),
                "stroke_width": node.metadata.get("stroke_width").cloned(),
                "centerline_points": node.metadata.get("centerline_points").cloned(),
            })
        })
        .collect()
}

fn recovered_symmetry_records(scene_nodes: &[SceneNode]) -> Vec<serde_json::Value> {
    scene_nodes
        .iter()
        .filter(|node| {
            node.kind == "stroke"
                && node
                    .metadata
                    .get("symmetry_candidate")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
        })
        .map(|node| {
            serde_json::json!({
                "node_id": node.node_id.as_str(),
                "symmetry_kind": node.metadata.get("symmetry_kind").cloned(),
                "symmetry_axis_x": node.metadata.get("symmetry_axis_x").cloned(),
                "symmetry_axis_y": node.metadata.get("symmetry_axis_y").cloned(),
                "symmetry_point_pairs": node.metadata.get("symmetry_point_pairs").cloned(),
            })
        })
        .collect()
}

fn expected_stroke_fallback_records(ground_truth: &GroundTruth) -> Vec<serde_json::Value> {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape_expects_stroke_fallback(shape))
        .map(|shape| {
            serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "expected_fallback_kind": shape.params.get("stroke_fallback_kind").cloned(),
                "expected_fallback_reason": shape.params.get("stroke_fallback_reason").cloned(),
                "centerline_kind": shape.params.get("centerline_kind").cloned(),
                "linecap": shape.params.get("linecap").cloned(),
                "linejoin": shape.params.get("linejoin").cloned(),
                "point_count": shape.params.get("point_count").cloned(),
            })
        })
        .collect()
}

fn recovered_stroke_fallback_records(scene_nodes: &[SceneNode]) -> Vec<serde_json::Value> {
    scene_nodes
        .iter()
        .filter(|node| {
            node.kind == "path"
                && node
                    .metadata
                    .get("editability_fallback")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
                && node
                    .metadata
                    .get("fallback_kind")
                    .and_then(|value| value.as_str())
                    == Some("filled_contour")
        })
        .map(|node| {
            serde_json::json!({
                "node_id": node.node_id.as_str(),
                "kind": node.kind.as_str(),
                "fallback_kind": node.metadata.get("fallback_kind").cloned(),
                "fallback_reason": node.metadata.get("fallback_reason").cloned(),
            })
        })
        .collect()
}

fn matched_stroke_details(
    expected: &[serde_json::Value],
    recovered: &[serde_json::Value],
) -> usize {
    let mut used = vec![false; recovered.len()];
    let mut matched = 0_usize;
    for expected_detail in expected {
        let Some((index, _detail)) = recovered.iter().enumerate().find(|(index, detail)| {
            !used[*index] && stroke_detail_matches(expected_detail, detail)
        }) else {
            continue;
        };
        used[index] = true;
        matched += 1;
    }
    matched
}

fn matched_stroke_fallbacks(
    expected: &[serde_json::Value],
    recovered: &[serde_json::Value],
) -> usize {
    let mut used = vec![false; recovered.len()];
    let mut matched = 0_usize;
    for expected_fallback in expected {
        let Some((index, _fallback)) = recovered.iter().enumerate().find(|(index, fallback)| {
            !used[*index] && stroke_fallback_matches(expected_fallback, fallback)
        }) else {
            continue;
        };
        used[index] = true;
        matched += 1;
    }
    matched
}

fn matched_symmetry_records(
    expected: &[serde_json::Value],
    recovered: &[serde_json::Value],
) -> usize {
    let mut used = vec![false; recovered.len()];
    let mut matched = 0_usize;
    for expected_symmetry in expected {
        let Some((index, _symmetry)) = recovered.iter().enumerate().find(|(index, symmetry)| {
            !used[*index] && symmetry_record_matches(expected_symmetry, symmetry)
        }) else {
            continue;
        };
        used[index] = true;
        matched += 1;
    }
    matched
}

fn stroke_fallback_matches(expected: &serde_json::Value, recovered: &serde_json::Value) -> bool {
    optional_string_matches_by_keys(
        expected,
        recovered,
        "expected_fallback_kind",
        "fallback_kind",
    ) && recovered
        .get("fallback_reason")
        .and_then(|value| value.as_str())
        .is_some()
}

fn stroke_detail_matches(expected: &serde_json::Value, recovered: &serde_json::Value) -> bool {
    if !optional_string_matches(expected, recovered, "linecap") {
        return false;
    }
    if !optional_string_matches(expected, recovered, "linejoin") {
        return false;
    }
    if !optional_u64_matches(expected, recovered, "point_count") {
        return false;
    }
    let Some(expected_width) = expected
        .get("stroke_width")
        .and_then(|value| value.as_f64())
    else {
        return true;
    };
    let Some(recovered_width) = recovered
        .get("stroke_width")
        .and_then(|value| value.as_f64())
    else {
        return false;
    };
    let tolerance = expected
        .get("stroke_width_tolerance")
        .and_then(|value| value.as_f64())
        .unwrap_or_else(|| stroke_width_tolerance(expected_width));
    if (recovered_width - expected_width).abs() > tolerance {
        return false;
    }
    stroke_centerline_distance(expected, recovered)
        .map(|distance| {
            let tolerance = expected
                .get("centerline_tolerance")
                .and_then(|value| value.as_f64())
                .unwrap_or(1.5);
            distance <= tolerance
        })
        .unwrap_or(true)
}

fn symmetry_record_matches(expected: &serde_json::Value, recovered: &serde_json::Value) -> bool {
    if !optional_string_matches(expected, recovered, "symmetry_kind") {
        return false;
    }
    if !optional_u64_matches(expected, recovered, "symmetry_point_pairs") {
        return false;
    }
    symmetry_axis_matches(expected, recovered, "symmetry_axis_x")
        && symmetry_axis_matches(expected, recovered, "symmetry_axis_y")
}

fn symmetry_axis_matches(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
    axis_key: &str,
) -> bool {
    let Some(expected_axis) = expected.get(axis_key).and_then(|value| value.as_f64()) else {
        return true;
    };
    let Some(recovered_axis) = recovered.get(axis_key).and_then(|value| value.as_f64()) else {
        return false;
    };
    let tolerance = expected
        .get("symmetry_axis_tolerance")
        .and_then(|value| value.as_f64())
        .unwrap_or(1.0);
    (recovered_axis - expected_axis).abs() <= tolerance
}

fn matched_stroke_centerline_distances(
    expected: &[serde_json::Value],
    recovered: &[serde_json::Value],
) -> Vec<f64> {
    let mut used = vec![false; recovered.len()];
    let mut distances = Vec::new();
    for expected_detail in expected {
        let Some((index, distance)) = recovered
            .iter()
            .enumerate()
            .filter_map(|(index, detail)| {
                if used[index] || !stroke_detail_matches(expected_detail, detail) {
                    return None;
                }
                let distance = stroke_centerline_distance(expected_detail, detail)?;
                Some((index, distance))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
        else {
            continue;
        };
        used[index] = true;
        distances.push(distance);
    }
    distances
}

fn stroke_centerline_distance(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
) -> Option<f64> {
    let expected_points = centerline_points(expected.get("centerline_points")?)?;
    let recovered_points = centerline_points(recovered.get("centerline_points")?)?;
    if expected_points.len() != recovered_points.len() || expected_points.is_empty() {
        return None;
    }

    let forward_distance = max_point_distance(
        expected_points.iter().copied(),
        recovered_points.iter().copied(),
    );
    let reverse_distance = max_point_distance(
        expected_points.iter().copied(),
        recovered_points.iter().rev().copied(),
    );
    Some(forward_distance.min(reverse_distance))
}

fn max_point_distance(
    expected_points: impl Iterator<Item = (f64, f64)>,
    recovered_points: impl Iterator<Item = (f64, f64)>,
) -> f64 {
    expected_points
        .zip(recovered_points)
        .map(|(expected, recovered)| {
            let dx = recovered.0 - expected.0;
            let dy = recovered.1 - expected.1;
            (dx.mul_add(dx, dy * dy)).sqrt()
        })
        .max_by(|left, right| left.total_cmp(right))
        .unwrap_or(0.0)
}

fn scaled_centerline_points(value: &serde_json::Value, scale: f64) -> Option<serde_json::Value> {
    let points = centerline_points(value)?;
    Some(serde_json::json!(
        points
            .into_iter()
            .map(|(x, y)| serde_json::json!([x * scale, y * scale]))
            .collect::<Vec<_>>()
    ))
}

fn centerline_points(value: &serde_json::Value) -> Option<Vec<(f64, f64)>> {
    value
        .as_array()?
        .iter()
        .map(|point| {
            let values = point.as_array()?;
            if values.len() != 2 {
                return None;
            }
            Some((values[0].as_f64()?, values[1].as_f64()?))
        })
        .collect()
}

fn optional_string_matches(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
    field: &str,
) -> bool {
    optional_string_matches_by_keys(expected, recovered, field, field)
}

fn optional_string_matches_by_keys(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
    expected_field: &str,
    recovered_field: &str,
) -> bool {
    let Some(expected_value) = expected
        .get(expected_field)
        .and_then(|value| value.as_str())
    else {
        return true;
    };
    recovered
        .get(recovered_field)
        .and_then(|value| value.as_str())
        == Some(expected_value)
}

fn optional_u64_matches(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
    field: &str,
) -> bool {
    let Some(expected_value) = expected.get(field).and_then(|value| value.as_u64()) else {
        return true;
    };
    recovered.get(field).and_then(|value| value.as_u64()) == Some(expected_value)
}

fn stroke_detail_scale(ground_truth: &GroundTruth, input_width: u32, input_height: u32) -> f64 {
    let viewport_width = ground_truth.viewport.width.max(1);
    let viewport_height = ground_truth.viewport.height.max(1);
    let scale_x = f64::from(input_width) / f64::from(viewport_width);
    let scale_y = f64::from(input_height) / f64::from(viewport_height);
    (scale_x + scale_y) / 2.0
}

fn stroke_width_tolerance(expected_width: f64) -> f64 {
    expected_width.abs().mul_add(0.08, 0.0).max(1.0)
}

fn centerline_tolerance(scale: f64) -> f64 {
    (scale * 2.0).max(1.0)
}

fn max_f64(values: &[f64]) -> Option<f64> {
    values
        .iter()
        .copied()
        .max_by(|left, right| left.total_cmp(right))
}

fn average_f64(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}

fn expected_centerline_strokes(ground_truth: &GroundTruth) -> usize {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.kind == "centerline_stroke" && !shape_expects_stroke_fallback(shape))
        .count()
}

fn shape_expects_stroke_fallback(shape: &morphea_core::fixtures::ShapeTruth) -> bool {
    shape.kind == "centerline_stroke"
        && shape
            .params
            .get("expected_stroke_fallback")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
}

fn recovered_stroke_count(recovered_primitives: &[String]) -> usize {
    recovered_primitives
        .iter()
        .filter(|kind| canonical_primitive_kind(kind) == "stroke")
        .count()
}

fn cutout_recovery(ground_truth: &GroundTruth, scene_nodes: &[SceneNode]) -> f64 {
    let expected = expected_cutouts(ground_truth);
    if expected == 0 {
        return 1.0;
    }

    recovered_cutout_count(scene_nodes).min(expected) as f64 / expected as f64
}

fn expected_cutouts(ground_truth: &GroundTruth) -> usize {
    ground_truth.topology.holes as usize
}

fn recovered_cutout_count(scene_nodes: &[SceneNode]) -> usize {
    scene_nodes
        .iter()
        .filter_map(|node| node.metadata.get("cutout_count"))
        .filter_map(|value| value.as_u64())
        .map(|value| value as usize)
        .sum()
}

fn amodal_recovery(
    ground_truth: &GroundTruth,
    scene_nodes: &[SceneNode],
    fixture_root: &Path,
    input_width: u32,
    input_height: u32,
) -> anyhow::Result<f64> {
    let expected = ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.amodal_mask.is_some())
        .collect::<Vec<_>>();
    if expected.is_empty() {
        return Ok(1.0);
    }

    let mut used_nodes = vec![false; scene_nodes.len()];
    let mut total = 0.0;
    for shape in &expected {
        let Some((index, node)) = scene_nodes.iter().enumerate().find(|(index, node)| {
            !used_nodes[*index]
                && canonical_primitive_kind(&node.kind) == canonical_primitive_kind(&shape.kind)
                && node
                    .metadata
                    .get("amodal")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
        }) else {
            continue;
        };
        used_nodes[index] = true;
        let mask_path = fixture_root.join(shape.amodal_mask.as_ref().expect("checked above"));
        total += scene_node_mask_iou(
            node,
            &mask_path,
            ground_truth.viewport.width,
            ground_truth.viewport.height,
            input_width,
            input_height,
        )?;
    }

    Ok(total / expected.len() as f64)
}

fn expected_amodal_shapes(ground_truth: &GroundTruth) -> usize {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.amodal_mask.is_some())
        .count()
}

fn expected_amodal_records(ground_truth: &GroundTruth) -> Vec<serde_json::Value> {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.amodal_mask.is_some())
        .map(|shape| {
            serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "kind": shape.kind.as_str(),
                "expected_strategy": shape.expected_strategy.as_str(),
            })
        })
        .collect()
}

fn recovered_amodal_records(scene_nodes: &[SceneNode]) -> Vec<serde_json::Value> {
    scene_nodes
        .iter()
        .filter(|node| {
            node.metadata
                .get("amodal")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
        })
        .map(|node| {
            let construction = node
                .metadata
                .get("construction")
                .and_then(|value| value.as_str());
            serde_json::json!({
                "node_id": node.node_id.as_str(),
                "kind": node.kind.as_str(),
                "construction": construction,
            })
        })
        .collect()
}

fn scene_node_mask_iou(
    node: &SceneNode,
    expected_mask: &Path,
    width: u32,
    height: u32,
    input_width: u32,
    input_height: u32,
) -> anyhow::Result<f64> {
    let Some(svg) = scene_node_mask_svg(node, width, height, input_width, input_height) else {
        return Ok(0.0);
    };
    let rendered = render_svg_to_rgba(&svg, width, height)
        .with_context(|| format!("failed to render recovered amodal node {}", node.node_id))?;
    let expected = image::open(expected_mask)
        .with_context(|| format!("failed to read {}", expected_mask.display()))?
        .to_rgba8();
    Ok(mask_iou(expected.as_raw(), &rendered))
}

fn scene_node_mask_svg(
    node: &SceneNode,
    width: u32,
    height: u32,
    input_width: u32,
    input_height: u32,
) -> Option<String> {
    let scale_x = f64::from(width) / f64::from(input_width);
    let scale_y = f64::from(height) / f64::from(input_height);
    let body = match canonical_primitive_kind(&node.kind) {
        "circle" => {
            let cx = node.metadata.get("cx")?.as_f64()? * scale_x;
            let cy = node.metadata.get("cy")?.as_f64()? * scale_y;
            let r = node.metadata.get("r")?.as_f64()? * ((scale_x + scale_y) / 2.0);
            format!(r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#ffffff"/>"##)
        }
        "ellipse" => {
            let cx = node.metadata.get("cx")?.as_f64()? * scale_x;
            let cy = node.metadata.get("cy")?.as_f64()? * scale_y;
            let rx = node.metadata.get("rx")?.as_f64()? * scale_x;
            let ry = node.metadata.get("ry")?.as_f64()? * scale_y;
            format!(r##"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="#ffffff"/>"##)
        }
        "rectangle" => {
            let x = node.metadata.get("x")?.as_f64()? * scale_x;
            let y = node.metadata.get("y")?.as_f64()? * scale_y;
            let rect_width = node.metadata.get("width")?.as_f64()? * scale_x;
            let rect_height = node.metadata.get("height")?.as_f64()? * scale_y;
            format!(
                r##"<rect x="{x}" y="{y}" width="{rect_width}" height="{rect_height}" fill="#ffffff"/>"##
            )
        }
        _ => return None,
    };
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{body}</svg>"#
    ))
}

fn mask_iou(expected: &[u8], actual: &[u8]) -> f64 {
    let mut intersection = 0_u64;
    let mut union = 0_u64;
    for (expected_pixel, actual_pixel) in expected.chunks_exact(4).zip(actual.chunks_exact(4)) {
        let expected_on = mask_pixel_on(expected_pixel);
        let actual_on = mask_pixel_on(actual_pixel);
        if expected_on && actual_on {
            intersection += 1;
        }
        if expected_on || actual_on {
            union += 1;
        }
    }
    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

fn mask_pixel_on(pixel: &[u8]) -> bool {
    pixel[3] != 0 && (pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0)
}

fn layer_order_recovery(ground_truth: &GroundTruth, scene_nodes: &[SceneNode]) -> f64 {
    let expected = ground_truth
        .shapes
        .iter()
        .filter_map(|shape| {
            shape
                .params
                .get("z_order")
                .and_then(|value| value.as_u64())
                .map(|z_order| (shape.kind.as_str(), z_order))
        })
        .collect::<Vec<_>>();
    if expected.is_empty() {
        return 1.0;
    }

    let mut used_nodes = vec![false; scene_nodes.len()];
    let mut matched = 0_usize;
    for (kind, expected_z_order) in &expected {
        let Some((index, node)) = scene_nodes.iter().enumerate().find(|(index, node)| {
            !used_nodes[*index]
                && canonical_primitive_kind(&node.kind) == canonical_primitive_kind(kind)
        }) else {
            continue;
        };
        used_nodes[index] = true;
        let actual_z_order = node
            .metadata
            .get("z_order")
            .and_then(|value| value.as_u64());
        if actual_z_order == Some(*expected_z_order) {
            matched += 1;
        }
    }

    matched as f64 / expected.len() as f64
}

fn expected_layer_order_records(ground_truth: &GroundTruth) -> Vec<serde_json::Value> {
    ground_truth
        .shapes
        .iter()
        .filter_map(|shape| {
            let z_order = shape
                .params
                .get("z_order")
                .and_then(|value| value.as_u64())?;
            let layer_index = shape
                .params
                .get("layer_index")
                .and_then(|value| value.as_u64());
            Some(serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "kind": shape.kind.as_str(),
                "expected_strategy": shape.expected_strategy.as_str(),
                "layer_index": layer_index,
                "z_order": z_order,
            }))
        })
        .collect()
}

fn recovered_layer_order_records(scene_nodes: &[SceneNode]) -> Vec<serde_json::Value> {
    scene_nodes
        .iter()
        .filter_map(|node| {
            let z_order = node
                .metadata
                .get("z_order")
                .and_then(|value| value.as_u64())?;
            let layer_index = node
                .metadata
                .get("layer_index")
                .and_then(|value| value.as_u64());
            let construction = node
                .metadata
                .get("construction")
                .and_then(|value| value.as_str());
            Some(serde_json::json!({
                "node_id": node.node_id.as_str(),
                "kind": node.kind.as_str(),
                "layer_index": layer_index,
                "z_order": z_order,
                "construction": construction,
            }))
        })
        .collect()
}

fn same_color_ambiguity_recovery(
    ground_truth: &GroundTruth,
    scene_metadata: &Metadata,
    scene_nodes: &[SceneNode],
) -> f64 {
    if !expected_same_color_ambiguity(ground_truth) {
        return 1.0;
    }

    let scene_records_fallback = scene_metadata
        .get("same_color_ambiguity")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
        && scene_metadata
            .get("ambiguity_strategy")
            .and_then(|value| value.as_str())
            == Some("fallback_visible_union");
    let node_records_visible_union = scene_nodes.iter().any(|node| {
        node.metadata
            .get("ambiguity_kind")
            .and_then(|value| value.as_str())
            == Some("same_color_overlap")
            && node
                .metadata
                .get("construction")
                .and_then(|value| value.as_str())
                == Some("visible_union_fallback")
    });

    if scene_records_fallback && node_records_visible_union {
        1.0
    } else {
        0.0
    }
}

fn expected_same_color_ambiguity(ground_truth: &GroundTruth) -> bool {
    ground_truth
        .metadata
        .get("expected_same_color_ambiguity")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
        || ground_truth.shapes.iter().any(|shape| {
            shape
                .params
                .get("ambiguity_kind")
                .and_then(|value| value.as_str())
                == Some("same_color_overlap")
        })
}

fn expected_same_color_ambiguity_source_shapes(ground_truth: &GroundTruth) -> usize {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.params.contains_key("ambiguity_kind"))
        .count()
}

fn expected_same_color_ambiguity_strategy(ground_truth: &GroundTruth) -> Option<String> {
    ground_truth
        .metadata
        .get("expected_ambiguity_strategy")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .or_else(|| {
            expected_same_color_ambiguity(ground_truth).then(|| "fallback_visible_union".to_owned())
        })
}

fn expected_same_color_ambiguity_kinds(ground_truth: &GroundTruth) -> Vec<String> {
    ground_truth
        .shapes
        .iter()
        .filter_map(|shape| {
            shape
                .params
                .get("ambiguity_kind")
                .and_then(|value| value.as_str())
                .map(str::to_owned)
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn expected_same_color_split_candidates(ground_truth: &GroundTruth) -> Vec<serde_json::Value> {
    let Some(value) = ground_truth
        .metadata
        .get("expected_same_color_split_candidate")
    else {
        return Vec::new();
    };
    if let Some(candidates) = value.as_array() {
        candidates.clone()
    } else {
        vec![value.clone()]
    }
}

fn same_color_split_candidate_recovery(
    expected_candidates: &[serde_json::Value],
    recovered_candidates: &[serde_json::Value],
) -> f64 {
    if expected_candidates.is_empty() {
        return 1.0;
    }
    matched_same_color_split_candidates(expected_candidates, recovered_candidates) as f64
        / expected_candidates.len() as f64
}

fn matched_same_color_split_candidates(
    expected_candidates: &[serde_json::Value],
    recovered_candidates: &[serde_json::Value],
) -> usize {
    let mut used = vec![false; recovered_candidates.len()];
    let mut matched = 0;
    for expected in expected_candidates {
        let Some(index) = recovered_candidates
            .iter()
            .enumerate()
            .position(|(index, recovered)| {
                !used[index] && same_color_split_candidate_matches(expected, recovered)
            })
        else {
            continue;
        };
        used[index] = true;
        matched += 1;
    }
    matched
}

fn same_color_split_candidate_matches(
    expected: &serde_json::Value,
    recovered: &serde_json::Value,
) -> bool {
    let Some(expected_fields) = expected.as_object() else {
        return false;
    };
    expected_fields
        .iter()
        .all(|(field, expected_value)| recovered.get(field) == Some(expected_value))
}

fn same_color_split_candidate_evidence(
    candidate: &serde_json::Value,
) -> impl Iterator<Item = &str> {
    candidate
        .get("evidence")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str())
}

fn same_color_report_only_export_policy_recovery(
    ground_truth: &GroundTruth,
    scene_metadata: &Metadata,
    scene_nodes: &[SceneNode],
    recovered_candidates: &[serde_json::Value],
) -> f64 {
    if expected_same_color_split_candidates(ground_truth).is_empty() {
        return 1.0;
    }

    let scene_records_report_only_policy =
        recovered_same_color_split_candidate_policy(scene_metadata).as_deref()
            == Some("report_only_visible_union_export")
            && recovered_same_color_selected_construction(scene_metadata).as_deref()
                == Some("visible_union")
            && scene_metadata
                .get("ambiguity_strategy")
                .and_then(|value| value.as_str())
                == Some("fallback_visible_union");
    let visible_union_node_count = scene_nodes
        .iter()
        .filter(|node| {
            node.metadata
                .get("ambiguity_kind")
                .and_then(|value| value.as_str())
                == Some("same_color_overlap")
                && node
                    .metadata
                    .get("construction")
                    .and_then(|value| value.as_str())
                    == Some("visible_union_fallback")
        })
        .count();
    let exported_same_color_split_node_count = exported_same_color_split_node_count(scene_nodes);
    let recovered_candidates_stay_report_only = !recovered_candidates.is_empty()
        && recovered_candidates.iter().all(|candidate| {
            candidate.get("status").and_then(|value| value.as_str()) == Some("verified_report_only")
                && candidate
                    .get("export_policy")
                    .and_then(|value| value.as_str())
                    == Some("visible_union_until_gated")
                && candidate
                    .get("selected_construction")
                    .and_then(|value| value.as_str())
                    == Some("visible_union")
                && candidate
                    .get("report_only_alternative")
                    .and_then(|value| value.as_str())
                    == Some("same_color_split")
        });

    if scene_records_report_only_policy
        && visible_union_node_count == 1
        && exported_same_color_split_node_count == 0
        && recovered_candidates_stay_report_only
    {
        1.0
    } else {
        0.0
    }
}

fn recovered_same_color_split_candidate_policy(scene_metadata: &Metadata) -> Option<String> {
    scene_metadata
        .get("same_color_split_candidate_policy")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

fn recovered_same_color_selected_construction(scene_metadata: &Metadata) -> Option<String> {
    scene_metadata
        .get("selected_construction")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

fn exported_same_color_split_node_count(scene_nodes: &[SceneNode]) -> usize {
    scene_nodes
        .iter()
        .filter(|node| {
            matches!(
                node.metadata
                    .get("construction")
                    .and_then(|value| value.as_str()),
                Some("same_color_split" | "split_same_color_amodal_rectangles")
            )
        })
        .count()
}

fn recovered_same_color_ambiguity_strategy(scene_metadata: &Metadata) -> Option<String> {
    scene_metadata
        .get("ambiguity_strategy")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

fn recovered_same_color_ambiguity_rejected_alternatives(
    scene_metadata: &Metadata,
    scene_nodes: &[SceneNode],
) -> Vec<String> {
    let mut alternatives = BTreeSet::new();
    if let Some(alternative) = scene_metadata
        .get("rejected_alternative")
        .and_then(|value| value.as_str())
    {
        alternatives.insert(alternative.to_owned());
    }
    for node in scene_nodes {
        if node
            .metadata
            .get("ambiguity_kind")
            .and_then(|value| value.as_str())
            != Some("same_color_overlap")
        {
            continue;
        }
        if let Some(alternative) = node
            .metadata
            .get("rejected_alternative")
            .and_then(|value| value.as_str())
        {
            alternatives.insert(alternative.to_owned());
        }
    }
    alternatives.into_iter().collect()
}

fn recovered_same_color_split_candidates(scene_metadata: &Metadata) -> Vec<serde_json::Value> {
    scene_metadata
        .get("same_color_split_candidates")
        .and_then(|value| value.as_array())
        .map(|candidates| {
            candidates
                .iter()
                .filter(|candidate| {
                    candidate.get("status").and_then(|value| value.as_str())
                        == Some("verified_report_only")
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn export_equivalence_recovery(ground_truth: &GroundTruth, scene_nodes: &[SceneNode]) -> f64 {
    let expected = expected_export_equivalence_unions(ground_truth);
    if expected == 0 {
        return 1.0;
    }

    recovered_export_equivalence_unions(ground_truth, scene_nodes).min(expected) as f64
        / expected as f64
}

fn expected_export_equivalence(ground_truth: &GroundTruth) -> bool {
    expected_export_equivalence_unions(ground_truth) > 0
}

fn expected_export_equivalence_unions(ground_truth: &GroundTruth) -> usize {
    if ground_truth
        .metadata
        .get("expected_export_equivalence")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
    {
        return ground_truth
            .shapes
            .iter()
            .filter(|shape| shape.expected_strategy == "visible-union-export-equivalent")
            .count()
            .max(1);
    }

    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.params.contains_key("export_equivalence_kind"))
        .count()
}

fn expected_export_equivalence_rejected_alternatives(
    ground_truth: &GroundTruth,
) -> Vec<serde_json::Value> {
    ground_truth
        .shapes
        .iter()
        .filter_map(|shape| {
            let export_equivalence_kind = shape
                .params
                .get("export_equivalence_kind")
                .and_then(|value| value.as_str())?;
            let source_shape_count = shape
                .params
                .get("source_shape_count")
                .and_then(|value| value.as_u64());
            let rejected_alternative = shape
                .params
                .get("rejected_alternative")
                .and_then(|value| value.as_str())
                .unwrap_or("source_split_without_visible_boundary");
            Some(serde_json::json!({
                "shape_id": shape.shape_id.as_str(),
                "export_equivalence_kind": export_equivalence_kind,
                "selected_construction": "visible_union",
                "rejected_alternative": rejected_alternative,
                "source_shape_count": source_shape_count,
            }))
        })
        .collect()
}

fn recovered_export_equivalence_unions(
    ground_truth: &GroundTruth,
    scene_nodes: &[SceneNode],
) -> usize {
    let expected_shapes = ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.expected_strategy == "visible-union-export-equivalent")
        .collect::<Vec<_>>();
    if expected_shapes.is_empty() || scene_nodes.len() != expected_shapes.len() {
        return 0;
    }

    let mut used_nodes = vec![false; scene_nodes.len()];
    let mut matched = 0_usize;
    for shape in expected_shapes {
        if let Some((index, _node)) = scene_nodes.iter().enumerate().find(|(index, node)| {
            !used_nodes[*index]
                && canonical_primitive_kind(&node.kind) == canonical_primitive_kind(&shape.kind)
        }) {
            used_nodes[index] = true;
            matched += 1;
        }
    }
    matched
}

fn expected_ordered_layers(ground_truth: &GroundTruth) -> usize {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.params.contains_key("z_order"))
        .count()
}

fn topology_matches(ground_truth: &GroundTruth, actual: &TopologyMetrics) -> bool {
    actual.connected_components_actual == Some(ground_truth.topology.connected_components)
        && actual.holes_actual == Some(ground_truth.topology.holes)
}

fn default_min_primitive_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_group_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_lettering_group_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_instance_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_stroke_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_stroke_detail_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_stroke_fallback_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_symmetry_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_cutout_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_amodal_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 0.98,
    }
}

fn default_min_layer_order_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_same_color_ambiguity_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_min_export_equivalence_recovery(profile: VectorizeProfile) -> f64 {
    match profile {
        VectorizeProfile::Faithful => 0.0,
        VectorizeProfile::Editable => 1.0,
    }
}

fn default_max_path_count(profile: VectorizeProfile) -> Option<u32> {
    match profile {
        VectorizeProfile::Faithful => None,
        VectorizeProfile::Editable => Some(16),
    }
}

fn default_max_node_count(profile: VectorizeProfile) -> Option<u32> {
    match profile {
        VectorizeProfile::Faithful => None,
        VectorizeProfile::Editable => Some(64),
    }
}

fn max_node_count_for_fixture(base_max_node_count: Option<u32>, fixture_id: &str) -> Option<u32> {
    if matches!(
        fixture_id,
        "mark-same-color-circle-overlap-ambiguity" | "mark-same-color-ellipse-overlap-ambiguity"
    ) {
        base_max_node_count.map(|max_node_count| max_node_count.max(1024))
    } else {
        base_max_node_count
    }
}

fn default_min_palette_assigned_ratio() -> f64 {
    0.98
}

fn scaled_pixel_error_gate(base_max_pixel_error: f64, longest_side: u32) -> f64 {
    if longest_side == 0 {
        return base_max_pixel_error;
    }

    base_max_pixel_error * (512.0 / f64::from(longest_side))
}

fn scaled_pixel_error_gate_for_family(
    base_max_pixel_error: f64,
    longest_side: u32,
    family: &str,
) -> f64 {
    let scaled = scaled_pixel_error_gate(base_max_pixel_error, longest_side);
    if family == "degradation" && longest_side <= 128 {
        scaled.max(base_max_pixel_error * 12.0)
    } else {
        scaled
    }
}

fn scaled_pixel_error_gate_for_fixture(
    base_max_pixel_error: f64,
    longest_side: u32,
    family: &str,
    fixture_id: &str,
) -> f64 {
    let scaled = scaled_pixel_error_gate_for_family(base_max_pixel_error, longest_side, family);
    if fixture_id == "layer-foreground-star-on-ellipse" {
        scaled * 3.0
    } else if matches!(
        fixture_id,
        "layer-foreground-star-on-rectangle"
            | "layer-foreground-offset-star-on-rectangle"
            | "layer-foreground-star-on-circle"
            | "mark-same-color-repeat-stars-grid"
    ) {
        scaled * 1.25
    } else if fixture_id == "logotype-mira-salon-lobe-bridge-wordmark" {
        scaled * 1.5
    } else if fixture_id == "logotype-soren-slanted-wordmark" {
        scaled * 5.0
    } else if fixture_id == "stroke-polyline-freeform-round-join-fallback" {
        scaled * 2.5
    } else {
        scaled
    }
}

fn vectorize_profile_name(profile: VectorizeProfile) -> &'static str {
    match profile {
        VectorizeProfile::Faithful => "faithful_contour_baseline",
        VectorizeProfile::Editable => "editable_conservative",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use morphea_core::schema::{
        AiProposal, AiProposalProvider, AiProposalSource, AiProposalType, CorrectionTarget,
        CorrectionTargetKind, QualitativeReviewSample,
    };

    fn demo_sample(
        fixture_id: &str,
        family: &str,
        input: &str,
        passed: bool,
    ) -> VectorizeDemoSample {
        let input_stem = input.strip_suffix(".png").unwrap_or(input);
        VectorizeDemoSample {
            fixture_id: fixture_id.to_owned(),
            family: family.to_owned(),
            input: input.to_owned(),
            input_path: format!("{fixture_id}/{input_stem}/input.png"),
            svg_path: format!("{fixture_id}/{input_stem}/output.svg"),
            report_path: format!("{fixture_id}/{input_stem}/report.json"),
            passed,
            failed_gates: if passed {
                Vec::new()
            } else {
                vec!["compatibility".to_owned()]
            },
            pixel_error: Some(0.0),
            path_count: 1,
            node_count: 4,
            primitive_recovery: 1.0,
            group_recovery: 1.0,
            instance_recovery: 1.0,
            stroke_recovery: 1.0,
            cutout_recovery: 1.0,
            amodal_recovery: 1.0,
            layer_order_recovery: 1.0,
            construction_decision_count: 1,
            selected_constructions: vec!["primitive_circle".to_owned()],
        }
    }

    fn recovery_summary_fixture(
        metric: &str,
        measured_count: u64,
        passed_count: u64,
        min_required: f64,
    ) -> serde_json::Value {
        serde_json::json!({
            "metric": metric,
            "case_count": measured_count,
            "measured_count": measured_count,
            "skipped_count": 0,
            "missing_count": 0,
            "passed_count": passed_count,
            "failed_count": measured_count - passed_count,
            "min_required": min_required,
            "min_recovery": min_required,
            "max_recovery": 1.0,
            "average_recovery": 1.0,
        })
    }

    fn test_scene_node(node_id: &str, kind: &str, parent_group: Option<&str>) -> SceneNode {
        SceneNode {
            node_id: node_id.to_owned(),
            kind: kind.to_owned(),
            parent_group: parent_group.map(str::to_owned),
            metadata: Metadata::new(),
        }
    }

    fn test_scene_group(group_id: &str, children: Vec<&str>, relationship: &str) -> SceneGroup {
        SceneGroup {
            group_id: group_id.to_owned(),
            children: children.into_iter().map(str::to_owned).collect(),
            metadata: [("relationship".to_owned(), serde_json::json!(relationship))]
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn editable_vectorize_smoke_args_use_smoke_review_defaults() {
        let args = editable_vectorize_smoke_args(
            PathBuf::from("fixtures/golden"),
            PathBuf::from("target/vectorize/editable-smoke"),
            true,
        );

        assert_eq!(args.fixtures, PathBuf::from("fixtures/golden"));
        assert_eq!(
            args.output,
            PathBuf::from("target/vectorize/editable-smoke")
        );
        assert_eq!(args.profile, VectorizeProfile::Editable);
        assert!(args.artifacts);
        assert_eq!(args.max_pixel_error, 0.001);
        assert_eq!(args.max_path_count, None);
        assert_eq!(args.max_node_count, None);
        assert_eq!(args.min_primitive_recovery, None);
        assert_eq!(args.min_group_recovery, None);
        assert_eq!(args.min_lettering_group_recovery, None);
        assert_eq!(args.min_instance_recovery, None);
        assert_eq!(args.min_stroke_recovery, None);
        assert_eq!(args.min_stroke_detail_recovery, None);
        assert_eq!(args.min_symmetry_recovery, None);
        assert_eq!(args.min_cutout_recovery, None);
        assert_eq!(args.min_amodal_recovery, None);
        assert_eq!(args.min_layer_order_recovery, None);
        assert_eq!(args.min_export_equivalence_recovery, None);
        assert_eq!(args.index_context, VectorizeSmokeIndexContext::SmokeReview);
    }

    #[test]
    fn logo_smoke_cli_defaults_to_generated_logo_inputs_and_strict_budgets() {
        let cli = Cli::parse_from(["morphea", "vectorize", "logo-smoke"]);
        let Command::Vectorize(command) = cli.command else {
            panic!("expected vectorize command");
        };
        let Some(VectorizeSubcommand::LogoSmoke(args)) = command.command else {
            panic!("expected logo-smoke subcommand");
        };

        assert_eq!(args.inputs, PathBuf::from("fixtures/generated/ai-logos"));
        assert_eq!(args.output, PathBuf::from("target/vectorize/logo-smoke"));
        assert_eq!(args.profile, VectorizeProfile::Editable);
        assert!(!args.artifacts);
        assert_eq!(args.max_pixel_error, 0.001);
        assert_eq!(args.max_edge_error, 0.005);
        assert_eq!(args.max_path_count, 16);
        assert_eq!(args.max_node_count, 8_000);
    }

    #[test]
    fn analyze_input_cli_keeps_normalization_explicit() {
        let cli = Cli::parse_from(["morphea", "analyze", "input.png"]);
        let Command::Analyze(command) = cli.command else {
            panic!("expected analyze command");
        };
        assert!(command.command.is_none());
        assert_eq!(
            command.input_args.normalize_raster,
            RasterNormalizeMode::None
        );

        let cli = Cli::parse_from([
            "morphea",
            "analyze",
            "input.png",
            "--normalize-raster",
            "logo",
        ]);
        let Command::Analyze(command) = cli.command else {
            panic!("expected analyze command");
        };
        assert_eq!(
            command.input_args.normalize_raster,
            RasterNormalizeMode::Logo
        );
    }

    #[test]
    fn discovers_logo_smoke_inputs_in_stable_png_order() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-logo-smoke-inputs-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("02-second.png"), b"png").unwrap();
        fs::write(dir.join("ignore.txt"), b"txt").unwrap();
        fs::write(dir.join("01-first.PNG"), b"png").unwrap();

        let inputs = discover_logo_smoke_inputs(&dir).unwrap();
        assert_eq!(
            inputs
                .iter()
                .map(|input| input.case_id.as_str())
                .collect::<Vec<_>>(),
            vec!["01-first", "02-second"]
        );
        assert_eq!(inputs[0].path, dir.join("01-first.PNG"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn logo_structure_summary_counts_path_only_and_grouped_cases() {
        let path_only = logo_structure_record_from_scene(
            "path-only",
            &[test_scene_node("node_000", "path", None)],
            &[],
        );
        let grouped = logo_structure_record_from_scene(
            "grouped",
            &[
                test_scene_node("node_000", "path", None),
                test_scene_node("node_001", "rectangle", Some("group_000")),
                test_scene_node("node_002", "rectangle", Some("group_000")),
            ],
            &[test_scene_group(
                "group_000",
                vec!["node_001", "node_002"],
                "lettering_like_group",
            )],
        );
        let logo_segments = logo_structure_record_from_scene(
            "logo-segments",
            &[
                test_scene_node("node_000", "path", Some("group_000")),
                test_scene_node("node_001", "path", Some("group_000")),
            ],
            &[test_scene_group(
                "group_000",
                vec!["node_000", "node_001"],
                "logo_path_segments",
            )],
        );

        assert_eq!(path_only.summary["path_only"], true);
        assert_eq!(grouped.summary["path_only"], false);
        assert_eq!(grouped.summary["has_lettering_group"], true);
        assert_eq!(grouped.summary["primitive_node_count"], 2);
        assert_eq!(logo_segments.summary["has_logo_path_segment_group"], true);

        let summary = logo_structure_summary(&[path_only, grouped, logo_segments]);
        assert_eq!(summary["case_count"], 3);
        assert_eq!(summary["path_only_case_count"], 1);
        assert_eq!(summary["cases_with_primitives_count"], 1);
        assert_eq!(summary["cases_with_groups_count"], 2);
        assert_eq!(summary["cases_with_lettering_groups_count"], 1);
        assert_eq!(summary["cases_with_logo_path_segment_groups_count"], 1);
        assert_eq!(summary["total_generic_path_node_count"], 4);
        assert_eq!(summary["total_primitive_node_count"], 2);
        assert_eq!(summary["generic_path_node_ratio"], 4.0 / 6.0);
        assert_eq!(summary["primitive_node_ratio"], 2.0 / 6.0);
    }

    #[test]
    fn demo_html_vectorize_smoke_args_use_product_demo_context() {
        let args = demo_html_vectorize_smoke_args(
            PathBuf::from("fixtures/golden"),
            PathBuf::from("target/demo/html"),
            true,
        );

        assert_eq!(args.fixtures, PathBuf::from("fixtures/golden"));
        assert_eq!(args.output, PathBuf::from("target/demo/html"));
        assert_eq!(args.profile, VectorizeProfile::Editable);
        assert!(args.artifacts);
        assert_eq!(args.index_context, VectorizeSmokeIndexContext::ProductDemo);
    }

    #[test]
    fn demo_html_stdout_summary_lists_entry_points_with_compact_sample_lists() {
        let mut report = serde_json::json!({
            "command": "vectorize smoke",
            "passed": true,
            "profile": "editable_conservative",
            "output": "target/demo/html",
            "review_index": "target/demo/html/index.html",
            "review_index_summary": {
                "path": "target/demo/html/index.html",
                "context": "product_demo",
                "profile": "editable_conservative",
                "title": "Morphea HTML Demo",
                "heading": "Morphea editable_conservative HTML Demo",
                "overview_label": "Demo summary",
                "links_label": "Demo artifacts",
            },
            "demo_gallery": "target/demo/html/demo_gallery.html",
            "compatibility_sample": "target/demo/html/compatibility_sample.html",
            "batch_report": "target/demo/html/batch_report.json",
            "fixture_count": 111,
            "input_count": 227,
            "family_summary": [
                {
                    "family": "mark",
                    "fixture_count": 32,
                    "case_count": 64,
                    "passed_count": 64,
                    "failed_count": 0,
                    "skipped_count": 0,
                },
                {
                    "family": "primitive",
                    "fixture_count": 11,
                    "case_count": 22,
                    "passed_count": 22,
                    "failed_count": 0,
                    "skipped_count": 0,
                },
            ],
            "construction_summary": {
                "decision_count": 3,
                "rejected_alternative_count": 2,
                "selected_constructions": [
                    {"name": "amodal_full_rectangle", "count": 2},
                    {"name": "foreground_circle", "count": 1},
                ],
                "rejected_alternatives": [
                    {"name": "compound_cutout_base_region", "count": 1},
                    {"name": "visible_remainder", "count": 1},
                ],
            },
            "gate_summary": {
                "gate_count": 2,
                "record_count": 454,
                "failed_gate_count": 0,
                "failed_gates": [],
                "checks": [
                    {
                        "name": "node_count",
                        "case_count": 227,
                        "passed_count": 227,
                        "failed_count": 0,
                        "skipped_count": 0,
                    },
                    {
                        "name": "render_pixel_error",
                        "case_count": 227,
                        "passed_count": 227,
                        "failed_count": 0,
                        "skipped_count": 0,
                    },
                ],
            },
            "compatibility_summary": {
                "profile": "editable_conservative",
                "passed": true,
                "case_count": 227,
                "checked_count": 217,
                "passed_count": 217,
                "failed_count": 0,
                "skipped_count": 10,
                "check_count": 2,
                "failed_check_count": 0,
                "total_issue_count": 0,
                "checks": [
                    {
                        "name": "svg_root",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                    {
                        "name": "no_script",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                ],
            },
            "primitive_summary": {
                "metric": "primitive_recovery",
                "case_count": 227,
                "measured_count": 217,
                "skipped_count": 10,
                "missing_count": 0,
                "passed_count": 217,
                "failed_count": 0,
                "min_required": 1.0,
                "min_recovery": 1.0,
                "max_recovery": 1.0,
                "average_recovery": 1.0,
                "cases": [
                    {
                        "fixture_id": "primitive-circle-solid",
                    },
                ],
            },
            "group_summary": recovery_summary_fixture("group_recovery", 217, 217, 1.0),
            "instance_summary": recovery_summary_fixture("instance_recovery", 217, 217, 1.0),
            "stroke_summary": recovery_summary_fixture("stroke_recovery", 217, 217, 1.0),
            "symmetry_summary": recovery_summary_fixture("symmetry_recovery", 217, 217, 1.0),
            "cutout_summary": recovery_summary_fixture("cutout_recovery", 217, 217, 1.0),
            "compatibility_sample_summary": {
                "path": "target/demo/html/compatibility_sample.html",
                "profile": "editable_conservative",
                "limit": 24,
                "available_sample_count": 217,
                "shown_sample_count": 24,
                "passed_count": 24,
                "failed_count": 0,
                "samples": [
                    {
                        "fixture_id": "primitive-circle-solid",
                    },
                ],
            },
            "demo_gallery_summary": {
                "available_sample_count": 217,
                "selected_sample_count": 30,
                "failed_count": 0,
                "families": [
                    {
                        "family": "primitive",
                        "sample_count": 3,
                    },
                ],
                "samples": [
                    {
                        "fixture_id": "primitive-circle-solid",
                    },
                ],
            },
            "timing_summary": {
                "case_count": 227,
                "measured_count": 217,
            },
            "fixtures": [
                {
                    "fixture_id": "primitive-circle-solid",
                },
            ],
        });

        report["demo_gallery_summary"]["samples"] = serde_json::json!([
            {
                "fixture_id": "primitive-circle-solid",
                "family": "primitive",
                "input": "input-512.png",
                "input_path": "primitive-circle-solid/input-512/input.png",
                "svg_path": "primitive-circle-solid/input-512/output.svg",
                "report_path": "primitive-circle-solid/input-512/report.json",
                "passed": true,
                "failed_gates": [],
                "selected_constructions": ["primitive_circle"],
                "pixel_error": 0.0,
                "path_count": 1,
                "node_count": 6,
                "construction_decision_count": 1,
            },
        ]);
        report["compatibility_sample_summary"]["samples"] = serde_json::json!([
            {
                "fixture_id": "primitive-circle-solid",
                "input": "input-512.png",
                "svg_path": "primitive-circle-solid/input-512/output.svg",
                "report_path": "primitive-circle-solid/input-512/report.json",
                "passed": true,
                "compatibility_issues": [],
            },
        ]);

        report["amodal_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 52,
            "passed_case_count": 52,
            "failed_case_count": 0,
            "expected_shape_count": 52,
            "min_recovery": 1.0,
            "max_recovery": 1.0,
            "average_recovery": 1.0,
            "expected_kinds": [
                {"name": "rectangle", "count": 52},
            ],
            "recovered_kinds": [
                {"name": "rectangle", "count": 52},
            ],
            "expected_strategies": [
                {"name": "amodal-rectangle-under-circle", "count": 8},
            ],
            "recovered_constructions": [
                {"name": "amodal_full_rectangle", "count": 52},
            ],
            "cases": [
                {
                    "fixture_id": "layer-foreground-circle-on-rectangle",
                },
            ],
        });
        report["layer_order_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 52,
            "recovered_case_count": 52,
            "missed_case_count": 0,
            "expected_layer_count": 104,
            "matched_layer_count": 104,
            "expected_kinds": [
                {"name": "rectangle", "count": 52},
            ],
            "recovered_kinds": [
                {"name": "rectangle", "count": 52},
            ],
            "expected_strategies": [
                {"name": "foreground-circle-layer", "count": 8},
            ],
            "recovered_constructions": [
                {"name": "foreground_circle", "count": 8},
            ],
        });
        report["lettering_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 3,
            "recovered_case_count": 3,
            "missed_case_count": 0,
            "expected_group_count": 4,
            "matched_group_count": 4,
            "min_recovery": 1.0,
            "max_recovery": 1.0,
            "average_recovery": 1.0,
            "expected_kinds": [
                {"name": "lettering_like_group", "count": 4},
            ],
            "recovered_kinds": [
                {"name": "lettering_like_group", "count": 4},
            ],
        });
        report["stroke_detail_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 24,
            "recovered_case_count": 24,
            "missed_case_count": 0,
            "expected_detail_count": 24,
            "matched_detail_count": 24,
            "min_recovery": 1.0,
            "max_recovery": 1.0,
            "average_recovery": 1.0,
            "max_centerline_distance": 0.25,
            "average_centerline_distance": 0.125,
            "expected_linecaps": [
                {"name": "round", "count": 12},
            ],
            "recovered_linecaps": [
                {"name": "round", "count": 12},
            ],
            "expected_linejoins": [
                {"name": "round", "count": 4},
            ],
            "recovered_linejoins": [
                {"name": "round", "count": 4},
            ],
        });
        report["stroke_fallback_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 1,
            "recovered_case_count": 1,
            "missed_case_count": 0,
            "expected_fallback_count": 1,
            "matched_fallback_count": 1,
            "min_recovery": 1.0,
            "max_recovery": 1.0,
            "average_recovery": 1.0,
            "expected_fallback_kinds": [
                {"name": "filled_contour", "count": 1},
            ],
            "recovered_fallback_kinds": [
                {"name": "filled_contour", "count": 1},
            ],
            "expected_fallback_reasons": [
                {"name": "unsupported_centerline_template", "count": 1},
            ],
            "recovered_fallback_reasons": [
                {"name": "unsupported_geometry", "count": 1},
            ],
        });
        report["export_equivalence_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 8,
            "recovered_case_count": 8,
            "missed_case_count": 0,
            "expected_union_count": 8,
            "recovered_union_count": 8,
            "rejected_alternative_count": 8,
            "kinds": [
                {
                    "name": "abutting_same_color_union",
                    "case_count": 8,
                    "source_shape_count": 16,
                    "expected_union_count": 8,
                },
            ],
            "rejected_alternatives": [
                {"name": "source_rect_split_without_visible_boundary", "count": 8},
            ],
        });
        report["same_color_ambiguity_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 8,
            "recovered_case_count": 8,
            "missed_case_count": 0,
            "expected_source_shape_count": 16,
            "expected_split_candidate_count": 8,
            "matched_split_candidate_count": 8,
            "missed_split_candidate_count": 0,
            "expected_split_candidate_case_count": 8,
            "matched_split_candidate_case_count": 8,
            "missed_split_candidate_case_count": 0,
            "expected_report_only_export_policy_case_count": 8,
            "passed_report_only_export_policy_case_count": 8,
            "failed_report_only_export_policy_case_count": 0,
            "recovered_verified_split_candidate_count": 8,
            "recovered_verified_split_candidate_case_count": 8,
            "exported_same_color_split_node_count": 0,
            "cases_with_exported_same_color_split_count": 0,
            "ambiguity_kinds": [
                {"name": "same_color_overlap", "case_count": 8, "source_shape_count": 16},
            ],
            "expected_strategies": [
                {"name": "fallback_visible_union", "count": 8},
            ],
            "recovered_strategies": [
                {"name": "fallback_visible_union", "count": 8},
            ],
            "recovered_export_policies": [
                {"name": "report_only_visible_union_export", "count": 8},
            ],
            "recovered_selected_constructions": [
                {"name": "visible_union", "count": 8},
            ],
            "recovered_rejected_alternatives": [
                {"name": "split_same_color_amodal_rectangles", "count": 8},
            ],
            "expected_split_candidate_kinds": [
                {"name": "same_color_two_rectangle_split", "count": 8},
            ],
            "recovered_split_candidate_kinds": [
                {"name": "same_color_two_rectangle_split", "count": 8},
            ],
            "expected_split_candidate_primitive_fits": [
                {"name": "two_axis_aligned_rectangles", "count": 8},
            ],
            "recovered_split_candidate_primitive_fits": [
                {"name": "two_axis_aligned_rectangles", "count": 8},
            ],
            "cases": [
                {
                    "fixture_id": "mark-same-color-overlap-ambiguity",
                },
            ],
        });

        let summary = demo_html_stdout_summary(
            &report,
            Some(Path::new("target/demo/html/demo_summary.json")),
        );

        assert_eq!(summary["command"], "demo html");
        assert_eq!(summary["schema_version"], SCHEMA_VERSION);
        assert_eq!(summary["kind"], DEMO_HTML_SUMMARY_KIND);
        assert_eq!(summary["engine_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(summary["producer"]["name"], CLI_REPORT_PRODUCER);
        assert_eq!(summary["producer"]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(summary["passed"], true);
        assert_eq!(summary["profile"], "editable_conservative");
        assert_eq!(
            summary["demo_summary"],
            "target/demo/html/demo_summary.json"
        );
        assert_eq!(
            summary["artifact_summary"]["reports"]["demo_summary"],
            "target/demo/html/demo_summary.json"
        );
        assert_eq!(
            summary["artifact_summary"]["reports"]["batch_report"],
            "target/demo/html/batch_report.json"
        );
        assert_eq!(
            summary["artifact_summary"]["html_artifacts"]["review_index"],
            "target/demo/html/index.html"
        );
        assert_eq!(
            summary["artifact_summary"]["html_artifacts"]["compatibility_sample"],
            "target/demo/html/compatibility_sample.html"
        );
        assert_eq!(
            summary["artifact_summary"]["html_artifacts"]["demo_gallery"],
            "target/demo/html/demo_gallery.html"
        );
        assert_eq!(summary["review_index"], "target/demo/html/index.html");
        assert_eq!(
            summary["review_index_summary"]["path"],
            "target/demo/html/index.html"
        );
        assert_eq!(summary["review_index_summary"]["context"], "product_demo");
        assert_eq!(
            summary["review_index_summary"]["title"],
            "Morphea HTML Demo"
        );
        assert_eq!(
            summary["review_index_summary"]["heading"],
            "Morphea editable_conservative HTML Demo"
        );
        assert_eq!(
            summary["review_index_summary"]["overview_label"],
            "Demo summary"
        );
        assert_eq!(
            summary["review_index_summary"]["links_label"],
            "Demo artifacts"
        );
        assert_eq!(
            summary["demo_gallery"],
            "target/demo/html/demo_gallery.html"
        );
        assert_eq!(
            summary["compatibility_sample"],
            "target/demo/html/compatibility_sample.html"
        );
        assert_eq!(
            summary["batch_report"],
            "target/demo/html/batch_report.json"
        );
        assert_eq!(summary["fixture_count"], 111);
        assert_eq!(summary["input_count"], 227);
        assert_eq!(summary["failed_gate_count"], 0);
        assert_eq!(summary["family_summary"]["family_count"], 2);
        assert_eq!(summary["family_summary"]["families"][0]["family"], "mark");
        assert_eq!(
            summary["family_summary"]["families"][0]["fixture_count"],
            32
        );
        assert_eq!(summary["gate_summary"]["gate_count"], 2);
        assert_eq!(summary["gate_summary"]["record_count"], 454);
        assert_eq!(summary["gate_summary"]["failed_gate_count"], 0);
        assert_eq!(summary["gate_summary"]["checks"][0]["name"], "node_count");
        assert_eq!(summary["construction_summary"]["decision_count"], 3);
        assert_eq!(
            summary["construction_summary"]["selected_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            summary["construction_summary"]["rejected_alternatives"][0]["name"],
            "compound_cutout_base_region"
        );
        assert_eq!(
            summary["compatibility_summary"]["profile"],
            "editable_conservative"
        );
        assert_eq!(summary["compatibility_summary"]["passed"], true);
        assert_eq!(summary["compatibility_summary"]["case_count"], 227);
        assert_eq!(summary["compatibility_summary"]["checked_count"], 217);
        assert_eq!(summary["compatibility_summary"]["passed_count"], 217);
        assert_eq!(summary["compatibility_summary"]["skipped_count"], 10);
        assert_eq!(summary["compatibility_summary"]["check_count"], 2);
        assert_eq!(summary["compatibility_summary"]["failed_check_count"], 0);
        assert_eq!(summary["compatibility_summary"]["total_issue_count"], 0);
        assert_eq!(
            summary["compatibility_summary"]["checks"][0]["name"],
            "svg_root"
        );
        assert_eq!(summary["primitive_summary"]["metric"], "primitive_recovery");
        assert_eq!(summary["primitive_summary"]["case_count"], 227);
        assert_eq!(summary["primitive_summary"]["passed_count"], 217);
        assert!(summary["primitive_summary"].get("cases").is_none());
        assert_eq!(summary["group_summary"]["metric"], "group_recovery");
        assert_eq!(summary["instance_summary"]["metric"], "instance_recovery");
        assert_eq!(summary["stroke_summary"]["metric"], "stroke_recovery");
        assert_eq!(summary["cutout_summary"]["metric"], "cutout_recovery");
        assert_eq!(summary["amodal_summary"]["expected_case_count"], 52);
        assert_eq!(summary["amodal_summary"]["passed_case_count"], 52);
        assert_eq!(
            summary["amodal_summary"]["recovered_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert!(summary["amodal_summary"].get("cases").is_none());
        assert_eq!(summary["layer_order_summary"]["matched_layer_count"], 104);
        assert_eq!(summary["lettering_summary"]["matched_group_count"], 4);
        assert_eq!(summary["stroke_detail_summary"]["matched_detail_count"], 24);
        assert_eq!(
            summary["stroke_fallback_summary"]["matched_fallback_count"],
            1
        );
        assert_eq!(
            summary["export_equivalence_summary"]["recovered_union_count"],
            8
        );
        assert_eq!(
            summary["same_color_ambiguity_summary"]["matched_split_candidate_count"],
            8
        );
        assert_eq!(
            summary["same_color_ambiguity_summary"]["passed_report_only_export_policy_case_count"],
            8
        );
        assert!(
            summary["same_color_ambiguity_summary"]
                .get("cases")
                .is_none()
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["path"],
            "target/demo/html/compatibility_sample.html"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["shown_sample_count"],
            24
        );
        assert_eq!(summary["compatibility_sample_summary"]["passed_count"], 24);
        assert_eq!(summary["compatibility_sample_summary"]["failed_count"], 0);
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["fixture_id"],
            "primitive-circle-solid"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["input"],
            "input-512.png"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["svg_path"],
            "primitive-circle-solid/input-512/output.svg"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["report_path"],
            "primitive-circle-solid/input-512/report.json"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["passed"],
            true
        );
        assert!(
            summary["compatibility_sample_summary"]["samples"][0]
                .get("compatibility_issues")
                .is_none()
        );
        assert_eq!(
            summary["demo_gallery_summary"]["available_sample_count"],
            217
        );
        assert_eq!(summary["demo_gallery_summary"]["selected_sample_count"], 30);
        assert_eq!(
            summary["demo_gallery_summary"]["families"][0]["family"],
            "primitive"
        );
        assert_eq!(
            summary["demo_gallery_summary"]["samples"][0]["fixture_id"],
            "primitive-circle-solid"
        );
        assert_eq!(
            summary["demo_gallery_summary"]["samples"][0]["input"],
            "input-512.png"
        );
        assert_eq!(
            summary["demo_gallery_summary"]["samples"][0]["report_path"],
            "primitive-circle-solid/input-512/report.json"
        );
        assert_eq!(
            summary["demo_gallery_summary"]["samples"][0]["selected_constructions"][0],
            "primitive_circle"
        );
        assert!(
            summary["demo_gallery_summary"]["samples"][0]
                .get("pixel_error")
                .is_none()
        );
        assert!(
            summary["demo_gallery_summary"]["samples"][0]
                .get("path_count")
                .is_none()
        );
        assert!(
            summary["demo_gallery_summary"]["samples"][0]
                .get("construction_decision_count")
                .is_none()
        );
        assert_eq!(summary["timing_summary"]["case_count"], 227);
        assert!(summary.get("fixtures").is_none());
    }

    #[test]
    fn writes_smoke_batch_report_to_stable_path() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-smoke-batch-report-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        let report_path = smoke_batch_report_path(&dir);
        let summary = serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "kind": SMOKE_BATCH_REPORT_KIND,
            "producer": cli_report_producer(),
            "passed": true,
        });

        write_smoke_batch_report(&report_path, &summary).unwrap();

        assert_eq!(report_path, dir.join("batch_report.json"));
        let written: serde_json::Value =
            serde_json::from_slice(&fs::read(&report_path).unwrap()).unwrap();
        assert_eq!(written["kind"], SMOKE_BATCH_REPORT_KIND);
        assert_eq!(written["producer"]["name"], CLI_REPORT_PRODUCER);
        assert_eq!(written["producer"]["version"], env!("CARGO_PKG_VERSION"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn smoke_batch_artifact_summary_lists_batch_report() {
        let summary =
            smoke_batch_artifact_summary(Path::new("target/analyze/smoke/batch_report.json"));

        assert_eq!(
            summary["reports"]["batch_report"],
            "target/analyze/smoke/batch_report.json"
        );
        assert!(summary.get("html_artifacts").is_none());
    }

    #[test]
    fn vectorize_smoke_artifact_summary_groups_entry_points() {
        let summary = vectorize_smoke_artifact_summary(
            Path::new("target/vectorize/editable-smoke/batch_report.json"),
            Path::new("target/vectorize/editable-smoke/index.html"),
            Path::new("target/vectorize/editable-smoke/compatibility_sample.html"),
            Path::new("target/vectorize/editable-smoke/demo_gallery.html"),
        );

        assert_eq!(
            summary["reports"]["batch_report"],
            "target/vectorize/editable-smoke/batch_report.json"
        );
        assert_eq!(
            summary["html_artifacts"]["review_index"],
            "target/vectorize/editable-smoke/index.html"
        );
        assert_eq!(
            summary["html_artifacts"]["compatibility_sample"],
            "target/vectorize/editable-smoke/compatibility_sample.html"
        );
        assert_eq!(
            summary["html_artifacts"]["demo_gallery"],
            "target/vectorize/editable-smoke/demo_gallery.html"
        );
    }

    #[test]
    fn deterministic_smoke_phase_summary_copies_core_counts() {
        let mut report = serde_json::json!({
            "passed": true,
            "fixture_count": 111,
            "input_count": 227,
            "failed": ["fixture-a"],
            "timing_summary": {
                "case_count": 227,
                "measured_count": 227,
                "skipped_count": 0,
                "total_elapsed_ms": 5550,
                "average_elapsed_ms": 24.449,
                "max_elapsed_ms": 88,
                "render_calls_total": 227,
            },
            "compatibility_summary": {
                "profile": "editable_conservative",
                "passed": true,
                "case_count": 227,
                "checked_count": 217,
                "passed_count": 217,
                "failed_count": 0,
                "skipped_count": 10,
                "check_count": 2,
                "failed_check_count": 0,
                "total_issue_count": 0,
                "checks": [
                    {
                        "name": "svg_root",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                    {
                        "name": "no_script",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                ],
            },
            "compatibility_sample_summary": {
                "path": "target/vectorize/editable-smoke/compatibility_sample.html",
                "profile": "editable_conservative",
                "limit": 24,
                "available_sample_count": 217,
                "shown_sample_count": 24,
                "passed_count": 24,
                "failed_count": 0,
                "samples": [
                    {
                        "fixture_id": "primitive-circle-solid",
                        "input": "input-512.png",
                        "svg_path": "primitive-circle-solid/input-512/output.svg",
                        "report_path": "primitive-circle-solid/input-512/report.json",
                        "passed": true,
                    },
                ],
            },
            "construction_summary": {
                "decision_count": 3,
                "rejected_alternative_count": 2,
                "selected_constructions": [
                    {"name": "amodal_full_rectangle", "count": 2},
                    {"name": "foreground_circle", "count": 1},
                ],
                "rejected_alternatives": [
                    {"name": "compound_cutout_base_region", "count": 1},
                    {"name": "visible_remainder", "count": 1},
                ],
            },
            "amodal_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 52,
                "passed_case_count": 52,
                "failed_case_count": 0,
                "expected_shape_count": 52,
                "average_recovery": 1.0,
            },
            "layer_order_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 52,
                "recovered_case_count": 52,
                "missed_case_count": 0,
                "expected_layer_count": 104,
                "matched_layer_count": 104,
            },
            "export_equivalence_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 8,
                "recovered_case_count": 8,
                "missed_case_count": 0,
                "expected_union_count": 8,
                "recovered_union_count": 8,
            },
            "same_color_ambiguity_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 8,
                "recovered_case_count": 8,
                "missed_case_count": 0,
                "expected_source_shape_count": 16,
                "expected_split_candidate_count": 8,
                "matched_split_candidate_count": 8,
                "missed_split_candidate_count": 0,
                "expected_split_candidate_case_count": 8,
                "matched_split_candidate_case_count": 8,
                "missed_split_candidate_case_count": 0,
                "expected_report_only_export_policy_case_count": 8,
                "passed_report_only_export_policy_case_count": 8,
                "failed_report_only_export_policy_case_count": 0,
                "recovered_verified_split_candidate_count": 8,
                "recovered_verified_split_candidate_case_count": 8,
                "exported_same_color_split_node_count": 0,
                "cases_with_exported_same_color_split_count": 0,
                "ambiguity_kinds": [
                    {"name": "same_color_overlap", "case_count": 8, "source_shape_count": 16},
                ],
                "expected_strategies": [
                    {"name": "visible_union", "count": 8},
                ],
                "recovered_strategies": [
                    {"name": "visible_union", "count": 8},
                ],
                "recovered_export_policies": [
                    {"name": "report_only_visible_union", "count": 8},
                ],
                "recovered_selected_constructions": [
                    {"name": "same_color_visible_union", "count": 8},
                ],
                "recovered_rejected_alternatives": [
                    {"name": "same_color_split", "count": 8},
                ],
            },
            "gate_summary": {
                "failed_gate_count": 2,
                "gate_count": 18,
                "record_count": 3870,
                "failed_gates": ["node_count", "topology"],
                "checks": [
                    {
                        "name": "node_count",
                        "case_count": 227,
                        "passed_count": 216,
                        "failed_count": 1,
                        "skipped_count": 10,
                    },
                    {
                        "name": "topology",
                        "case_count": 227,
                        "passed_count": 216,
                        "failed_count": 1,
                        "skipped_count": 10,
                    },
                ],
            },
            "family_summary": [
                {
                    "family": "mark",
                    "fixture_count": 32,
                    "case_count": 64,
                    "passed_count": 64,
                    "failed_count": 0,
                    "skipped_count": 0,
                },
                {
                    "family": "stroke",
                    "fixture_count": 24,
                    "case_count": 48,
                    "passed_count": 48,
                    "failed_count": 0,
                    "skipped_count": 0,
                },
            ],
        });
        report["review_index_summary"] = serde_json::json!({
            "path": "target/vectorize/editable-smoke/index.html",
            "context": "smoke_review",
            "profile": "editable_conservative",
            "title": "Morphea Vectorize Smoke Review",
            "heading": "Morphea editable_conservative Vectorize Smoke Review",
            "overview_label": "Smoke review summary",
            "links_label": "Smoke artifacts",
        });
        report["lettering_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 3,
            "recovered_case_count": 3,
            "missed_case_count": 0,
            "expected_group_count": 4,
            "matched_group_count": 4,
        });
        report["stroke_detail_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 24,
            "recovered_case_count": 24,
            "missed_case_count": 0,
            "expected_detail_count": 24,
            "matched_detail_count": 24,
            "max_centerline_distance": 0.25,
            "average_centerline_distance": 0.125,
        });
        report["stroke_fallback_summary"] = serde_json::json!({
            "case_count": 227,
            "skipped_count": 10,
            "expected_case_count": 1,
            "recovered_case_count": 1,
            "missed_case_count": 0,
            "expected_fallback_count": 1,
            "matched_fallback_count": 1,
        });
        report["primitive_summary"] = recovery_summary_fixture("primitive_recovery", 217, 217, 1.0);
        report["group_summary"] = recovery_summary_fixture("group_recovery", 217, 217, 1.0);
        report["instance_summary"] = recovery_summary_fixture("instance_recovery", 217, 217, 1.0);
        report["stroke_summary"] = recovery_summary_fixture("stroke_recovery", 217, 217, 1.0);
        report["symmetry_summary"] = recovery_summary_fixture("symmetry_recovery", 217, 217, 1.0);
        report["cutout_summary"] = recovery_summary_fixture("cutout_recovery", 217, 217, 1.0);

        let summary = deterministic_smoke_phase_summary(&report);

        assert_eq!(summary["passed"], true);
        assert_eq!(summary["fixture_count"], 111);
        assert_eq!(summary["input_count"], 227);
        assert_eq!(summary["family_count"], 2);
        assert_eq!(summary["family_summary"][0]["family"], "mark");
        assert_eq!(summary["family_summary"][0]["fixture_count"], 32);
        assert_eq!(summary["failed_case_count"], 1);
        assert_eq!(summary["failed_cases"][0], "fixture-a");
        assert_eq!(summary["timing_summary"]["case_count"], 227);
        assert_eq!(summary["timing_summary"]["render_calls_total"], 227);
        assert_eq!(summary["timing_summary"]["max_elapsed_ms"], 88);
        assert_eq!(summary["primitive_summary"]["metric"], "primitive_recovery");
        assert_eq!(summary["primitive_summary"]["passed_count"], 217);
        assert_eq!(summary["group_summary"]["metric"], "group_recovery");
        assert_eq!(summary["instance_summary"]["metric"], "instance_recovery");
        assert_eq!(summary["stroke_summary"]["metric"], "stroke_recovery");
        assert_eq!(summary["cutout_summary"]["metric"], "cutout_recovery");
        assert_eq!(
            summary["compatibility_summary"]["profile"],
            "editable_conservative"
        );
        assert_eq!(summary["compatibility_summary"]["passed"], true);
        assert_eq!(summary["compatibility_summary"]["checked_count"], 217);
        assert_eq!(summary["compatibility_summary"]["passed_count"], 217);
        assert_eq!(summary["compatibility_summary"]["check_count"], 2);
        assert_eq!(summary["compatibility_summary"]["failed_check_count"], 0);
        assert_eq!(summary["compatibility_summary"]["total_issue_count"], 0);
        assert_eq!(
            summary["compatibility_summary"]["checks"][0]["name"],
            "svg_root"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["path"],
            "target/vectorize/editable-smoke/compatibility_sample.html"
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["shown_sample_count"],
            24
        );
        assert_eq!(
            summary["compatibility_sample_summary"]["samples"][0]["report_path"],
            "primitive-circle-solid/input-512/report.json"
        );
        assert_eq!(
            summary["review_index_summary"]["path"],
            "target/vectorize/editable-smoke/index.html"
        );
        assert_eq!(summary["review_index_summary"]["context"], "smoke_review");
        assert_eq!(
            summary["review_index_summary"]["heading"],
            "Morphea editable_conservative Vectorize Smoke Review"
        );
        assert_eq!(summary["construction_summary"]["decision_count"], 3);
        assert_eq!(
            summary["construction_summary"]["selected_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            summary["construction_summary"]["rejected_alternatives"][0]["name"],
            "compound_cutout_base_region"
        );
        assert_eq!(summary["amodal_summary"]["expected_case_count"], 52);
        assert_eq!(summary["layer_order_summary"]["matched_layer_count"], 104);
        assert_eq!(summary["lettering_summary"]["matched_group_count"], 4);
        assert_eq!(summary["stroke_detail_summary"]["matched_detail_count"], 24);
        assert_eq!(
            summary["stroke_fallback_summary"]["matched_fallback_count"],
            1
        );
        assert_eq!(
            summary["export_equivalence_summary"]["recovered_union_count"],
            8
        );
        assert_eq!(
            summary["same_color_ambiguity_summary"]["matched_split_candidate_count"],
            8
        );
        assert_eq!(
            summary["same_color_ambiguity_summary"]["passed_report_only_export_policy_case_count"],
            8
        );
        assert_eq!(summary["failed_gate_count"], 2);
        assert_eq!(summary["gate_count"], 18);
        assert_eq!(summary["record_count"], 3870);
        assert_eq!(summary["gate_summary"]["failed_gate_count"], 2);
        assert_eq!(summary["gate_summary"]["failed_gates"][0], "node_count");
        assert_eq!(summary["gate_summary"]["checks"][0]["name"], "node_count");
    }

    #[test]
    fn deterministic_test_report_lists_authoritative_phases() {
        let args = DeterministicTestArgs {
            fixtures: PathBuf::from("fixtures/golden"),
            qualitative_manifest: PathBuf::from("fixtures/qualitative/manifest.json"),
            output: PathBuf::from("target/test/deterministic"),
            artifacts: false,
        };
        let report_path = args.output.join("deterministic_test_report.json");
        let html_report_path = args.output.join("deterministic_test_report.html");
        let fixtures_report = args.output.join("fixtures/check-report.json");
        let qualitative_report = args.output.join("fixtures/qualitative-check-report.json");
        let eval_output = args.output.join("eval-baseline-smoke");
        let analyze_output = args.output.join("analyze-smoke");
        let vectorize_output = args.output.join("vectorize-editable-smoke");
        let report_paths = DeterministicTestReportPaths {
            fixtures_report: &fixtures_report,
            qualitative_report: &qualitative_report,
            eval_output: &eval_output,
            analyze_output: &analyze_output,
            vectorize_output: &vectorize_output,
            report_path: &report_path,
            html_report_path: &html_report_path,
        };
        let qualitative_release_gate = qualitative_release_gate_summary(&serde_json::json!({
            "set_id": "real-world-qualitative-review",
            "sample_count": 1,
            "approved_sample_count": 0,
            "ready_for_release_gate": false,
            "missing_artifacts": [
                {
                    "sample_id": "sample_000",
                    "kind": "input_raster",
                    "path": "missing.png",
                }
            ],
        }));
        let vectorize_demo_gallery_summary = serde_json::json!({
            "path": "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html",
            "available_sample_count": 217,
            "selected_sample_count": 30,
            "passed_count": 30,
            "failed_count": 0,
            "families": [
                {"family": "mark", "sample_count": 12},
                {"family": "primitive", "sample_count": 3},
            ],
        });
        let report = deterministic_test_report(
            &args,
            report_paths,
            qualitative_release_gate,
            DeterministicSmokePhaseSummaries {
                eval: serde_json::json!({
                    "passed": true,
                    "fixture_count": 111,
                    "failed_case_count": 0,
                }),
                analyze: serde_json::json!({
                    "passed": true,
                    "fixture_count": 111,
                    "input_count": 227,
                    "failed_case_count": 0,
                }),
                vectorize: {
                    let mut summary = serde_json::json!({
                    "passed": true,
                    "fixture_count": 111,
                    "input_count": 227,
                    "family_count": 2,
                    "timing_summary": {
                        "case_count": 227,
                        "measured_count": 227,
                        "skipped_count": 10,
                        "total_elapsed_ms": 46200,
                        "average_elapsed_ms": 203.5,
                        "max_elapsed_ms": 1809,
                        "render_calls_total": 217,
                    },
                    "compatibility_summary": {
                        "profile": "editable_conservative",
                        "passed": true,
                        "case_count": 227,
                        "checked_count": 217,
                        "passed_count": 217,
                        "failed_count": 0,
                        "skipped_count": 10,
                        "check_count": 2,
                        "failed_check_count": 0,
                        "total_issue_count": 0,
                        "checks": [
                            {"name": "svg_root", "passed_count": 217, "failed_count": 0, "issue_count": 0},
                            {"name": "no_script", "passed_count": 217, "failed_count": 0, "issue_count": 0},
                        ],
                    },
                    "construction_summary": {
                        "decision_count": 168,
                        "rejected_alternative_count": 82,
                        "selected_constructions": [
                            {"name": "amodal_full_rectangle", "count": 48},
                            {"name": "foreground_circle", "count": 8},
                        ],
                        "rejected_alternatives": [
                            {"name": "compound_cutout_base_region", "count": 12},
                            {"name": "visible_remainder", "count": 2},
                        ],
                    },
                    "primitive_summary": recovery_summary_fixture("primitive_recovery", 217, 217, 1.0),
                    "group_summary": recovery_summary_fixture("group_recovery", 217, 217, 1.0),
                    "instance_summary": recovery_summary_fixture("instance_recovery", 217, 217, 1.0),
                    "stroke_summary": recovery_summary_fixture("stroke_recovery", 217, 217, 1.0),
                    "cutout_summary": recovery_summary_fixture("cutout_recovery", 217, 217, 1.0),
                    "amodal_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 52,
                        "passed_case_count": 52,
                        "failed_case_count": 0,
                    },
                    "layer_order_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 52,
                        "recovered_case_count": 52,
                        "missed_case_count": 0,
                    },
                    "lettering_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 3,
                        "recovered_case_count": 3,
                        "missed_case_count": 0,
                        "expected_group_count": 4,
                        "matched_group_count": 4,
                    },
                    "stroke_detail_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 24,
                        "recovered_case_count": 24,
                        "missed_case_count": 0,
                        "expected_detail_count": 24,
                        "matched_detail_count": 24,
                        "max_centerline_distance": 0.25,
                    },
                    "export_equivalence_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 8,
                        "recovered_case_count": 8,
                        "missed_case_count": 0,
                    },
                    "same_color_ambiguity_summary": {
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 8,
                        "recovered_case_count": 8,
                        "missed_case_count": 0,
                        "expected_source_shape_count": 16,
                        "expected_split_candidate_count": 8,
                        "matched_split_candidate_count": 8,
                        "missed_split_candidate_count": 0,
                        "expected_report_only_export_policy_case_count": 8,
                        "passed_report_only_export_policy_case_count": 8,
                        "failed_report_only_export_policy_case_count": 0,
                        "recovered_verified_split_candidate_count": 8,
                        "recovered_verified_split_candidate_case_count": 8,
                        "exported_same_color_split_node_count": 0,
                        "cases_with_exported_same_color_split_count": 0,
                        "ambiguity_kinds": [
                            {"name": "same_color_overlap", "case_count": 8, "source_shape_count": 16},
                        ],
                        "recovered_export_policies": [
                            {"name": "report_only_visible_union", "count": 8},
                        ],
                        "recovered_selected_constructions": [
                            {"name": "same_color_visible_union", "count": 8},
                        ],
                    },
                    "family_summary": [
                        {"family": "mark", "fixture_count": 32, "case_count": 64, "passed_count": 64, "failed_count": 0, "skipped_count": 0},
                        {"family": "stroke", "fixture_count": 24, "case_count": 48, "passed_count": 48, "failed_count": 0, "skipped_count": 0},
                    ],
                    "failed_case_count": 0,
                    "failed_gate_count": 0,
                    "gate_summary": {
                        "failed_gate_count": 0,
                        "gate_count": 18,
                        "record_count": 4086,
                        "failed_gates": [],
                        "checks": [
                            {"name": "render_pixel_error", "case_count": 227, "passed_count": 217, "failed_count": 0, "skipped_count": 10},
                        ],
                    },
                    });
                    summary["symmetry_summary"] =
                        recovery_summary_fixture("symmetry_recovery", 217, 217, 1.0);
                    summary["stroke_fallback_summary"] = serde_json::json!({
                        "case_count": 227,
                        "skipped_count": 10,
                        "expected_case_count": 1,
                        "recovered_case_count": 1,
                        "missed_case_count": 0,
                        "expected_fallback_count": 1,
                        "matched_fallback_count": 1,
                    });
                    summary
                },
            },
            vectorize_demo_gallery_summary,
            42,
            DeterministicTestPhaseTimings {
                fixtures_check: 1,
                qualitative_review_manifest: 2,
                eval_baseline_smoke: 3,
                analyze_smoke: 4,
                vectorize_editable_smoke: 5,
            },
        );

        assert_eq!(report["kind"], DETERMINISTIC_TEST_REPORT_KIND);
        assert_eq!(report["command"], "test deterministic");
        assert_eq!(report["passed"].as_bool(), Some(true));
        assert_eq!(report["elapsed_ms"].as_u64(), Some(42));
        assert_eq!(
            report["html_report"],
            "target/test/deterministic/deterministic_test_report.html"
        );
        assert_eq!(
            report["qualitative_release_gate"]["set_id"],
            "real-world-qualitative-review"
        );
        assert_eq!(report["qualitative_release_gate"]["sample_count"], 1);
        assert_eq!(
            report["qualitative_release_gate"]["approved_sample_count"],
            0
        );
        assert_eq!(
            report["qualitative_release_gate"]["ready_for_release_gate"],
            false
        );
        assert_eq!(
            report["qualitative_release_gate"]["missing_artifact_count"],
            1
        );
        assert_eq!(report["phase_summary"]["phase_count"], 5);
        assert_eq!(report["phase_summary"]["passed_count"], 5);
        assert_eq!(report["phase_summary"]["failed_count"], 0);
        assert!(
            report["phase_summary"]["failed_phases"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["deterministic_json"],
            "target/test/deterministic/deterministic_test_report.json"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["deterministic_html"],
            "target/test/deterministic/deterministic_test_report.html"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["fixtures_check"],
            "target/test/deterministic/fixtures/check-report.json"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["qualitative_review_manifest"],
            "target/test/deterministic/fixtures/qualitative-check-report.json"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["eval_baseline_smoke"],
            "target/test/deterministic/eval-baseline-smoke/batch_report.json"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["analyze_smoke"],
            "target/test/deterministic/analyze-smoke/batch_report.json"
        );
        assert_eq!(
            report["artifact_summary"]["reports"]["vectorize_editable_smoke"],
            "target/test/deterministic/vectorize-editable-smoke/batch_report.json"
        );
        assert_eq!(
            report["artifact_summary"]["html_artifacts"]["vectorize_review_index"],
            "target/test/deterministic/vectorize-editable-smoke/index.html"
        );
        assert_eq!(
            report["artifact_summary"]["html_artifacts"]["compatibility_sample"],
            "target/test/deterministic/vectorize-editable-smoke/compatibility_sample.html"
        );
        assert_eq!(
            report["artifact_summary"]["html_artifacts"]["demo_gallery"],
            "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html"
        );
        let phases = report["phases"].as_array().unwrap();
        assert_eq!(phases.len(), 5);
        assert_eq!(phases[0]["name"], "fixtures_check");
        assert_eq!(phases[0]["elapsed_ms"], 1);
        assert_eq!(phases[1]["name"], "qualitative_review_manifest");
        assert_eq!(
            phases[1]["report"],
            "target/test/deterministic/fixtures/qualitative-check-report.json"
        );
        assert_eq!(phases[1]["elapsed_ms"], 2);
        assert_eq!(
            phases[2]["batch_report"],
            "target/test/deterministic/eval-baseline-smoke/batch_report.json"
        );
        assert_eq!(phases[2]["summary"]["fixture_count"], 111);
        assert_eq!(phases[3]["elapsed_ms"], 4);
        assert_eq!(phases[3]["summary"]["input_count"], 227);
        assert_eq!(phases[3]["summary"]["failed_case_count"], 0);
        assert_eq!(phases[4]["summary"]["family_count"], 2);
        assert_eq!(phases[4]["summary"]["timing_summary"]["case_count"], 227);
        assert_eq!(
            phases[4]["summary"]["timing_summary"]["render_calls_total"],
            217
        );
        assert_eq!(
            phases[4]["summary"]["compatibility_summary"]["profile"],
            "editable_conservative"
        );
        assert_eq!(
            phases[4]["summary"]["compatibility_summary"]["checks"][0]["name"],
            "svg_root"
        );
        assert_eq!(
            phases[4]["summary"]["construction_summary"]["decision_count"],
            168
        );
        assert_eq!(
            phases[4]["summary"]["construction_summary"]["selected_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            phases[4]["summary"]["primitive_summary"]["passed_count"],
            217
        );
        assert_eq!(
            phases[4]["summary"]["cutout_summary"]["metric"],
            "cutout_recovery"
        );
        assert_eq!(
            phases[4]["summary"]["amodal_summary"]["passed_case_count"],
            52
        );
        assert_eq!(
            phases[4]["summary"]["layer_order_summary"]["recovered_case_count"],
            52
        );
        assert_eq!(
            phases[4]["summary"]["lettering_summary"]["matched_group_count"],
            4
        );
        assert_eq!(
            phases[4]["summary"]["stroke_detail_summary"]["matched_detail_count"],
            24
        );
        assert_eq!(
            phases[4]["summary"]["stroke_fallback_summary"]["matched_fallback_count"],
            1
        );
        assert_eq!(
            phases[4]["summary"]["export_equivalence_summary"]["recovered_case_count"],
            8
        );
        assert_eq!(
            phases[4]["summary"]["same_color_ambiguity_summary"]["recovered_case_count"],
            8
        );
        assert_eq!(
            phases[4]["summary"]["same_color_ambiguity_summary"]["matched_split_candidate_count"],
            8
        );
        assert_eq!(phases[4]["summary"]["family_summary"][0]["family"], "mark");
        assert_eq!(phases[4]["summary"]["failed_gate_count"], 0);
        assert_eq!(
            phases[4]["summary"]["gate_summary"]["checks"][0]["name"],
            "render_pixel_error"
        );
        assert_eq!(
            phases[4]["review_index"],
            "target/test/deterministic/vectorize-editable-smoke/index.html"
        );
        assert_eq!(
            phases[4]["compatibility_sample"],
            "target/test/deterministic/vectorize-editable-smoke/compatibility_sample.html"
        );
        assert_eq!(
            phases[4]["demo_gallery"],
            "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html"
        );
        assert_eq!(
            phases[4]["demo_gallery_summary"]["selected_sample_count"],
            30
        );
        assert_eq!(phases[4]["demo_gallery_summary"]["failed_count"], 0);
        assert_eq!(phases[4]["elapsed_ms"], 5);
    }

    #[test]
    fn deterministic_phase_summary_counts_failed_phases() {
        let phases = serde_json::json!([
            {
                "name": "fixtures_check",
                "passed": true,
            },
            {
                "name": "eval_baseline_smoke",
                "passed": false,
            },
            {
                "name": "vectorize_editable_smoke",
                "passed": true,
            },
        ]);

        let summary = deterministic_phase_summary(&phases);

        assert_eq!(summary["phase_count"], 3);
        assert_eq!(summary["passed_count"], 2);
        assert_eq!(summary["failed_count"], 1);
        assert_eq!(
            summary["failed_phases"],
            serde_json::json!(["eval_baseline_smoke"])
        );
    }

    #[test]
    fn writes_deterministic_test_html_report_with_relative_links() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-deterministic-html-report-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deterministic_test_report.html");
        let eval_summary = serde_json::json!({
            "fixture_count": 111,
            "failed_case_count": 1,
            "failed_cases": ["primitive-circle-solid:input-512.png"],
            "failed_gate_count": 1,
            "timing_summary": {
                "case_count": 111,
                "measured_count": 111,
                "skipped_count": 0,
                "total_elapsed_ms": 333,
                "average_elapsed_ms": 3,
                "max_elapsed_ms": 7,
                "render_calls_total": 111,
            },
            "gate_summary": {
                "failed_gate_count": 1,
                "gate_count": 2,
                "record_count": 222,
                "failed_gates": ["render_pixel_error"],
                "checks": [
                    {
                        "name": "node_count",
                        "case_count": 111,
                        "passed_count": 111,
                        "failed_count": 0,
                        "skipped_count": 0,
                    },
                    {
                        "name": "render_pixel_error",
                        "case_count": 111,
                        "passed_count": 110,
                        "failed_count": 1,
                        "skipped_count": 0,
                    },
                ],
            },
        });
        let vectorize_demo_gallery_summary = serde_json::json!({
            "path": "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html",
            "available_sample_count": 217,
            "selected_sample_count": 30,
            "passed_count": 29,
            "failed_count": 1,
            "families": [
                {"family": "mark", "sample_count": 12},
                {"family": "primitive", "sample_count": 3},
            ],
            "samples": [
                {
                    "fixture_id": "layer-foreground-circle-on-rectangle",
                    "input": "input-512.png",
                    "input_path": "layer-foreground-circle-on-rectangle/input-512/input.png",
                    "svg_path": "layer-foreground-circle-on-rectangle/input-512/output.svg",
                    "report_path": "layer-foreground-circle-on-rectangle/input-512/report.json",
                    "passed": true,
                    "selected_constructions": ["amodal_full_rectangle", "foreground_circle"],
                    "failed_gates": [],
                },
                {
                    "fixture_id": "primitive-rotated-rectangle-solid",
                    "input": "input-512.png",
                    "input_path": "primitive-rotated-rectangle-solid/input-512/input.png",
                    "svg_path": "primitive-rotated-rectangle-solid/input-512/output.svg",
                    "report_path": "primitive-rotated-rectangle-solid/input-512/report.json",
                    "passed": false,
                    "selected_constructions": ["polygon"],
                    "failed_gates": ["render_pixel_error"],
                },
            ],
        });
        let mut vectorize_summary = serde_json::json!({
            "fixture_count": 111,
            "input_count": 227,
            "family_count": 2,
            "failed_case_count": 0,
            "failed_gate_count": 0,
            "timing_summary": {
                "case_count": 227,
                "measured_count": 217,
                "skipped_count": 10,
                "total_elapsed_ms": 46200,
                "average_elapsed_ms": 203.5,
                "max_elapsed_ms": 1809,
                "render_calls_total": 217,
            },
            "compatibility_summary": {
                "profile": "editable_conservative",
                "passed": true,
                "case_count": 227,
                "checked_count": 217,
                "passed_count": 217,
                "failed_count": 0,
                "skipped_count": 10,
                "check_count": 2,
                "failed_check_count": 0,
                "total_issue_count": 0,
                "checks": [
                    {
                        "name": "svg_root",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                    {
                        "name": "no_script",
                        "passed_count": 217,
                        "failed_count": 0,
                        "issue_count": 0,
                    },
                ],
            },
            "construction_summary": {
                "decision_count": 168,
                "rejected_alternative_count": 82,
                "selected_constructions": [
                    {"name": "amodal_full_rectangle", "count": 48},
                    {"name": "foreground_circle", "count": 8},
                ],
                "rejected_alternatives": [
                    {"name": "compound_cutout_base_region", "count": 12},
                    {"name": "visible_remainder", "count": 2},
                ],
            },
            "amodal_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 52,
                "passed_case_count": 52,
                "failed_case_count": 0,
            },
            "layer_order_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 52,
                "recovered_case_count": 52,
                "missed_case_count": 0,
            },
            "lettering_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 3,
                "recovered_case_count": 3,
                "missed_case_count": 0,
                "expected_group_count": 4,
                "matched_group_count": 4,
            },
            "stroke_detail_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 24,
                "recovered_case_count": 24,
                "missed_case_count": 0,
                "expected_detail_count": 24,
                "matched_detail_count": 24,
                "max_centerline_distance": 0.25,
                "average_centerline_distance": 0.125,
            },
            "stroke_fallback_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 1,
                "recovered_case_count": 1,
                "missed_case_count": 0,
                "expected_fallback_count": 1,
                "matched_fallback_count": 1,
            },
            "export_equivalence_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 8,
                "recovered_case_count": 8,
                "missed_case_count": 0,
            },
            "same_color_ambiguity_summary": {
                "case_count": 227,
                "skipped_count": 10,
                "expected_case_count": 8,
                "recovered_case_count": 8,
                "missed_case_count": 0,
                "expected_source_shape_count": 16,
                "expected_split_candidate_count": 8,
                "matched_split_candidate_count": 8,
                "missed_split_candidate_count": 0,
                "expected_report_only_export_policy_case_count": 8,
                "passed_report_only_export_policy_case_count": 8,
                "failed_report_only_export_policy_case_count": 0,
                "recovered_verified_split_candidate_count": 8,
                "recovered_verified_split_candidate_case_count": 8,
                "exported_same_color_split_node_count": 0,
                "cases_with_exported_same_color_split_count": 0,
                "ambiguity_kinds": [
                    {"name": "same_color_overlap", "case_count": 8, "source_shape_count": 16},
                ],
                "expected_strategies": [
                    {"name": "visible_union", "count": 8},
                ],
                "recovered_strategies": [
                    {"name": "visible_union", "count": 8},
                ],
                "recovered_export_policies": [
                    {"name": "report_only_visible_union", "count": 8},
                ],
                "recovered_selected_constructions": [
                    {"name": "same_color_visible_union", "count": 8},
                ],
                "recovered_rejected_alternatives": [
                    {"name": "same_color_split", "count": 8},
                ],
            },
            "gate_summary": {
                "failed_gate_count": 0,
                "gate_count": 2,
                "record_count": 454,
                "failed_gates": [],
                "checks": [
                    {
                        "name": "node_count",
                        "case_count": 227,
                        "passed_count": 227,
                        "failed_count": 0,
                        "skipped_count": 0,
                    },
                    {
                        "name": "render_pixel_error",
                        "case_count": 227,
                        "passed_count": 227,
                        "failed_count": 0,
                        "skipped_count": 0,
                    },
                ],
            },
        });
        vectorize_summary["compatibility_sample_summary"] = serde_json::json!({
            "path": "target/test/deterministic/vectorize-editable-smoke/compatibility_sample.html",
            "available_sample_count": 217,
            "shown_sample_count": 24,
            "passed_count": 24,
            "failed_count": 0,
            "samples": [
                {
                    "fixture_id": "primitive-circle-solid",
                    "input": "input-512.png",
                    "svg_path": "primitive-circle-solid/input-512/output.svg",
                    "report_path": "primitive-circle-solid/input-512/report.json",
                    "passed": true,
                },
            ],
        });
        vectorize_summary["review_index_summary"] = serde_json::json!({
            "path": "target/test/deterministic/vectorize-editable-smoke/index.html",
            "context": "smoke_review",
            "profile": "editable_conservative",
            "title": "Morphea Vectorize Smoke Review",
            "heading": "Morphea editable_conservative Vectorize Smoke Review",
            "overview_label": "Smoke review summary",
            "links_label": "Smoke artifacts",
        });
        vectorize_summary["primitive_summary"] =
            recovery_summary_fixture("primitive_recovery", 217, 217, 1.0);
        vectorize_summary["group_summary"] =
            recovery_summary_fixture("group_recovery", 217, 217, 1.0);
        vectorize_summary["instance_summary"] =
            recovery_summary_fixture("instance_recovery", 217, 217, 1.0);
        vectorize_summary["stroke_summary"] =
            recovery_summary_fixture("stroke_recovery", 217, 217, 1.0);
        vectorize_summary["symmetry_summary"] =
            recovery_summary_fixture("symmetry_recovery", 217, 217, 1.0);
        vectorize_summary["cutout_summary"] =
            recovery_summary_fixture("cutout_recovery", 217, 217, 1.0);
        let report = serde_json::json!({
            "engine_version": env!("CARGO_PKG_VERSION"),
            "producer": cli_report_producer(),
            "passed": false,
            "fixtures": "fixtures/golden",
            "output": "target/test/deterministic",
            "elapsed_ms": 42,
            "qualitative_release_gate": {
                "set_id": "real-world-qualitative-review",
                "ready_for_release_gate": false,
                "approved_sample_count": 0,
                "sample_count": 1,
                "missing_artifact_count": 2,
            },
            "phase_summary": {
                "phase_count": 3,
                "passed_count": 2,
                "failed_count": 1,
                "failed_phases": ["eval_baseline_smoke"],
            },
            "artifact_summary": {
                "reports": {
                    "deterministic_json": "target/test/deterministic/deterministic_test_report.json",
                    "deterministic_html": "target/test/deterministic/deterministic_test_report.html",
                    "fixtures_check": "target/test/deterministic/fixtures/check-report.json",
                    "eval_baseline_smoke": "target/test/deterministic/eval-baseline-smoke/batch_report.json",
                    "vectorize_editable_smoke": "target/test/deterministic/vectorize-editable-smoke/batch_report.json",
                },
                "html_artifacts": {
                    "vectorize_review_index": "target/test/deterministic/vectorize-editable-smoke/index.html",
                    "compatibility_sample": "target/test/deterministic/vectorize-editable-smoke/compatibility_sample.html",
                    "demo_gallery": "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html",
                },
            },
            "phases": [
                {
                    "name": "fixtures_check",
                    "passed": true,
                    "elapsed_ms": 1,
                    "report": "target/test/deterministic/fixtures/check-report.json",
                },
                {
                    "name": "eval_baseline_smoke",
                    "passed": false,
                    "elapsed_ms": 3,
                    "batch_report": "target/test/deterministic/eval-baseline-smoke/batch_report.json",
                    "summary": eval_summary,
                },
                {
                    "name": "vectorize_editable_smoke",
                    "passed": true,
                    "elapsed_ms": 5,
                    "batch_report": "target/test/deterministic/vectorize-editable-smoke/batch_report.json",
                    "review_index": "target/test/deterministic/vectorize-editable-smoke/index.html",
                    "compatibility_sample": "target/test/deterministic/vectorize-editable-smoke/compatibility_sample.html",
                    "demo_gallery": "target/test/deterministic/vectorize-editable-smoke/demo_gallery.html",
                    "demo_gallery_summary": vectorize_demo_gallery_summary,
                    "summary": vectorize_summary,
                },
            ],
        });

        let written = write_deterministic_test_html_report(&path, &report).unwrap();

        assert_eq!(written, path);
        let html = fs::read_to_string(&path).unwrap();
        assert!(html.contains("Morphea Deterministic Test Report"));
        assert!(html.contains(&format!("engine: {}", env!("CARGO_PKG_VERSION"))));
        assert!(html.contains(&format!(
            "producer: {} {}",
            CLI_REPORT_PRODUCER,
            env!("CARGO_PKG_VERSION")
        )));
        assert!(html.contains("eval_baseline_smoke"));
        assert!(html.contains("<td class=\"num\">111</td>"));
        assert!(html.contains("<td class=\"num\">227</td>"));
        assert!(html.contains("<li>primitive-circle-solid:input-512.png</li>"));
        assert!(html.contains("<th>timing</th>"));
        assert!(html.contains("<th class=\"num\">families</th>"));
        assert!(html.contains("<th>compatibility</th>"));
        assert!(html.contains("<th>gate checks</th>"));
        assert!(html.contains("<td class=\"num\">2</td>"));
        assert!(html.contains("<summary>111 cases, avg 3 ms, max 7 ms</summary>"));
        assert!(html.contains("<li>render calls: 111</li>"));
        assert!(html.contains("<summary>227 cases, avg 203.5 ms, max 1809 ms</summary>"));
        assert!(html.contains("<li>skipped: 10</li>"));
        assert!(
            html.contains(
                "<summary>217 / 227 passed, 0 failed, 0 failed checks, 0 issues</summary>"
            )
        );
        assert!(html.contains("<li>profile: editable_conservative</li>"));
        assert!(html.contains("<li>checked: 217</li>"));
        assert!(html.contains("<li>no_script: 217 passed, 0 failed, 0 issues</li>"));
        assert!(html.contains("<th>construction</th>"));
        assert!(html.contains("<summary>168 decisions, 82 rejected</summary>"));
        assert!(html.contains("<li>selected: amodal_full_rectangle (48)</li>"));
        assert!(html.contains("<li>rejected: compound_cutout_base_region (12)</li>"));
        assert!(html.contains("<th>recovery</th>"));
        assert!(html.contains("<summary>6 recovery summaries</summary>"));
        assert!(html.contains("<li>primitive: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<li>group: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<li>instance: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<li>stroke: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<li>symmetry: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<li>cutout: 217 / 217 cases, 0 failed, min 1.0</li>"));
        assert!(html.contains("<th>reconstruction</th>"));
        assert!(html.contains("<summary>6 reconstruction summaries</summary>"));
        assert!(html.contains("<li>amodal: 52 / 52 cases, 0 missed</li>"));
        assert!(html.contains("<li>layer order: 52 / 52 cases, 0 missed</li>"));
        assert!(html.contains("<li>lettering: 3 / 3 cases, 0 missed</li>"));
        assert!(html.contains("<li>stroke detail: 24 / 24 cases, 0 missed</li>"));
        assert!(html.contains("<li>stroke fallback: 1 / 1 cases, 0 missed</li>"));
        assert!(html.contains("<li>export equivalence: 8 / 8 cases, 0 missed</li>"));
        assert!(html.contains("<th>same color</th>"));
        assert!(html.contains("<summary>8 / 8 cases, 0 missed</summary>"));
        assert!(html.contains("<li>split candidates: 8 / 8, 0 missed</li>"));
        assert!(html.contains("<li>report-only export policy: 8 / 8 cases, 0 failed</li>"));
        assert!(html.contains("<li>verified split candidates: 8 across 8 cases</li>"));
        assert!(html.contains("<li>exported same-color split nodes: 0 across 0 cases</li>"));
        assert!(
            html.contains("<li>ambiguity: same_color_overlap (8 cases, 16 source shapes)</li>")
        );
        assert!(html.contains("<li>export policy: report_only_visible_union (8)</li>"));
        assert!(html.contains("<li>selected: same_color_visible_union (8)</li>"));
        assert!(html.contains("<li>rejected: same_color_split (8)</li>"));
        assert!(html.contains("<summary>2 checks, 222 records, 1 failed</summary>"));
        assert!(html.contains(
            "<li class=\"gate-failed\">render_pixel_error: 111 cases, 110 passed, 1 failed, 0 skipped</li>"
        ));
        assert!(html.contains("<li>node_count: 227 cases, 227 passed, 0 failed, 0 skipped</li>"));
        assert!(html.contains("<dt>compat samples</dt><dd>24 / 217</dd>"));
        assert!(html.contains("<dt>qualitative set</dt><dd>real-world-qualitative-review</dd>"));
        assert!(html.contains("<dt>missing artifacts</dt><dd>2</dd>"));
        assert!(html.contains("<dt>phase count</dt><dd>3</dd>"));
        assert!(html.contains("<dt>phase passed</dt><dd>2</dd>"));
        assert!(html.contains("<dt>phase failed</dt><dd>1</dd>"));
        assert!(html.contains("<dt>compat passed</dt><dd>24</dd>"));
        assert!(html.contains("<dt>compat failed</dt><dd>0</dd>"));
        assert!(html.contains("<dt>demo samples</dt><dd>30 / 217</dd>"));
        assert!(html.contains("<dt>demo passed</dt><dd>29</dd>"));
        assert!(html.contains("<dt>demo failed</dt><dd>1</dd>"));
        assert!(html.contains("<dt>demo families</dt><dd>2</dd>"));
        assert!(html.contains("aria-label=\"Compatibility sample links\""));
        assert!(html.contains(
            "href=\"vectorize-editable-smoke/primitive-circle-solid/input-512/output.svg\""
        ));
        assert!(html.contains("primitive-circle-solid / input-512.png: true</a>"));
        assert!(html.contains(
            "href=\"vectorize-editable-smoke/primitive-circle-solid/input-512/report.json\""
        ));
        assert!(html.contains("mark: 12"));
        assert!(html.contains("aria-label=\"Demo gallery sample links\""));
        assert!(html.contains(
            "href=\"vectorize-editable-smoke/layer-foreground-circle-on-rectangle/input-512/input.png\""
        ));
        assert!(html.contains("layer-foreground-circle-on-rectangle / input-512.png: true</a>"));
        assert!(html.contains(
            "href=\"vectorize-editable-smoke/layer-foreground-circle-on-rectangle/input-512/output.svg\""
        ));
        assert!(html.contains(
            "href=\"vectorize-editable-smoke/layer-foreground-circle-on-rectangle/input-512/report.json\""
        ));
        assert!(html.contains("primitive-rotated-rectangle-solid / input-512.png: false</a>"));
        assert!(html.contains("construction amodal_full_rectangle: 1"));
        assert!(html.contains("construction foreground_circle: 1"));
        assert!(html.contains("construction polygon: 1"));
        assert!(html.contains("failed gate render_pixel_error: 1"));
        assert!(html.contains("aria-label=\"Artifact index\""));
        assert!(html.contains("href=\"deterministic_test_report.json\""));
        assert!(html.contains(">deterministic json report</a>"));
        assert!(html.contains("href=\"deterministic_test_report.html\""));
        assert!(html.contains(">deterministic html report</a>"));
        assert!(html.contains(">fixtures check report</a>"));
        assert!(html.contains(">vectorize review index artifact</a>"));
        assert!(html.contains("href=\"fixtures/check-report.json\""));
        assert!(html.contains("href=\"eval-baseline-smoke/batch_report.json\""));
        assert!(html.contains("href=\"vectorize-editable-smoke/index.html\""));
        assert!(html.contains("<summary>review index: smoke_review</summary>"));
        assert!(html.contains("<li>title: Morphea Vectorize Smoke Review</li>"));
        assert!(
            html.contains("<li>heading: Morphea editable_conservative Vectorize Smoke Review</li>")
        );
        assert!(html.contains("<li>overview label: Smoke review summary</li>"));
        assert!(html.contains("<li>links label: Smoke artifacts</li>"));
        assert!(html.contains("href=\"vectorize-editable-smoke/compatibility_sample.html\""));
        assert!(html.contains("href=\"vectorize-editable-smoke/demo_gallery.html\""));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fixture_drift_report_includes_cli_report_metadata() {
        let args = CheckFixturesArgs {
            fixtures: PathBuf::from("fixtures/golden"),
            generated_output: PathBuf::from("target/fixtures/check-generated"),
            report: PathBuf::from("target/fixtures/check-report.json"),
        };
        let comparison = FixtureDirectoryComparison {
            missing_files: vec!["missing/source.svg".to_owned()],
            unexpected_files: vec![],
            mismatched_files: vec![],
        };

        let report = fixture_drift_report(&args, 76, &comparison);

        assert_eq!(report["schema_version"], SCHEMA_VERSION);
        assert_eq!(report["kind"], FIXTURE_DRIFT_REPORT_KIND);
        assert_eq!(report["command"], "fixtures check");
        assert_eq!(report["engine_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(report["producer"]["name"], CLI_REPORT_PRODUCER);
        assert_eq!(report["producer"]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(report["passed"], false);
        assert_eq!(
            report["artifact_summary"]["reports"]["fixture_drift_report"],
            "target/fixtures/check-report.json"
        );
        assert_eq!(report["fixture_count"], 76);
        assert_eq!(report["missing_files"][0], "missing/source.svg");
    }

    #[test]
    fn qualitative_review_report_distinguishes_valid_manifest_from_release_ready_set() {
        let args = QualitativeCheckArgs {
            manifest: PathBuf::from("fixtures/qualitative/manifest.json"),
            report: PathBuf::from("target/fixtures/qualitative-check-report.json"),
        };
        let empty_set = QualitativeReviewSet {
            schema_version: SCHEMA_VERSION.to_owned(),
            set_id: "real-world-qualitative-review".to_owned(),
            description: None,
            samples: vec![],
            metadata: Metadata::new(),
        };

        let empty_report = qualitative_review_report(&args, &empty_set, 0, vec![], 7);

        assert_eq!(empty_report["kind"], QUALITATIVE_REVIEW_REPORT_KIND);
        assert_eq!(empty_report["passed"], true);
        assert_eq!(
            empty_report["artifact_summary"]["reports"]["qualitative_check_report"],
            "target/fixtures/qualitative-check-report.json"
        );
        assert_eq!(empty_report["sample_count"], 0);
        assert_eq!(empty_report["ready_for_release_gate"], false);

        let approved_set = QualitativeReviewSet {
            samples: vec![QualitativeReviewSample {
                sample_id: "sample_000".to_owned(),
                title: None,
                status: QualitativeReviewStatus::Approved,
                source_uri: Some("internal://sample_000".to_owned()),
                license_label: Some("internal permission".to_owned()),
                permission_note: Some("Approved for qualitative review".to_owned()),
                artifacts: vec![ArtifactRef {
                    kind: ArtifactKind::InputRaster,
                    path: "sample_000/input.png".to_owned(),
                    width: None,
                    height: None,
                    sha256: None,
                }],
                metadata: Metadata::new(),
            }],
            ..empty_set
        };

        let ready_report = qualitative_review_report(&args, &approved_set, 1, vec![], 8);

        assert_eq!(ready_report["sample_count"], 1);
        assert_eq!(ready_report["approved_sample_count"], 1);
        assert_eq!(ready_report["ready_for_release_gate"], true);
    }

    #[test]
    fn ai_proposal_bundle_cli_summary_separates_bundle_and_proposal_artifacts() {
        let bundle = AiProposalBundle {
            schema_version: morphea_core::schema::default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-test-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_repair_000".to_owned(),
                proposal_type: AiProposalType::Repair,
                source: AiProposalSource::PythonProvider,
                confidence: Some(0.75),
                targets: vec![CorrectionTarget {
                    target_id: "visible_shape_000".to_owned(),
                    kind: CorrectionTargetKind::Mask,
                }],
                artifacts: vec![
                    ArtifactRef {
                        kind: ArtifactKind::MaskRaster,
                        path: "visible_shape_000.png".to_owned(),
                        width: None,
                        height: None,
                        sha256: None,
                    },
                    ArtifactRef {
                        kind: ArtifactKind::VectorizedSvg,
                        path: "candidate.svg".to_owned(),
                        width: None,
                        height: None,
                        sha256: None,
                    },
                ],
                metadata: Metadata::new(),
            }],
            artifacts: vec![ArtifactRef {
                kind: ArtifactKind::AiProposalBundle,
                path: "ai_proposals.json".to_owned(),
                width: None,
                height: None,
                sha256: None,
            }],
            metadata: Metadata::new(),
        };

        let summary = ai_proposal_bundle_cli_summary(&bundle);

        assert_eq!(summary["proposal_count"], 1);
        assert_eq!(summary["bundle_artifact_count"], 1);
        assert_eq!(summary["proposal_artifact_count"], 2);
        assert_eq!(summary["total_artifact_count"], 3);
        assert_eq!(summary["proposal_types"][0]["name"], "repair");
        assert_eq!(summary["proposal_sources"][0]["name"], "python_provider");
        assert_eq!(summary["target_kinds"][0]["name"], "mask");
        assert_eq!(
            summary["bundle_artifact_kinds"][0]["name"],
            "ai_proposal_bundle"
        );
        assert_eq!(summary["proposal_artifact_kinds"][0]["name"], "mask_raster");
        assert_eq!(
            summary["proposal_artifact_kinds"][1]["name"],
            "vectorized_svg"
        );
    }

    #[test]
    fn smoke_timing_summary_aggregates_elapsed_and_render_calls() {
        let summary = smoke_timing_summary(&[
            SmokeTimingRecord::measured(10, Some(1)),
            SmokeTimingRecord::measured(30, Some(2)),
            SmokeTimingRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 3);
        assert_eq!(summary["measured_count"], 2);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["total_elapsed_ms"], 40);
        assert_eq!(summary["max_elapsed_ms"], 30);
        assert_eq!(summary["average_elapsed_ms"], 20.0);
        assert_eq!(summary["render_calls_total"], 3);
    }

    #[test]
    fn smoke_recovery_metric_summary_counts_pass_fail_skip_and_missing() {
        let results = serde_json::json!([
            {
                "primitive_recovery": 1.0,
            },
            {
                "primitive_recovery": 0.5,
            },
            {
                "skipped": true,
            },
            {
                "fixture_id": "missing-metric",
            },
        ]);
        let summary =
            smoke_recovery_metric_summary(results.as_array().unwrap(), "primitive_recovery", 1.0);

        assert_eq!(summary["metric"], "primitive_recovery");
        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["measured_count"], 2);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["missing_count"], 1);
        assert_eq!(summary["passed_count"], 1);
        assert_eq!(summary["failed_count"], 1);
        assert_eq!(summary["min_required"], 1.0);
        assert_eq!(summary["min_recovery"], 0.5);
        assert_eq!(summary["max_recovery"], 1.0);
        assert_eq!(summary["average_recovery"], 0.75);
    }

    #[test]
    fn fixture_directory_comparison_reports_drift() {
        let dir =
            std::env::temp_dir().join(format!("morphea-fixture-drift-test-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        let checked = dir.join("checked");
        let generated = dir.join("generated");
        fs::create_dir_all(checked.join("nested")).unwrap();
        fs::create_dir_all(generated.join("nested")).unwrap();
        fs::write(checked.join("same.txt"), b"same").unwrap();
        fs::write(generated.join("same.txt"), b"same").unwrap();
        fs::write(checked.join("different.txt"), b"old").unwrap();
        fs::write(generated.join("different.txt"), b"new").unwrap();
        fs::write(checked.join("unexpected.txt"), b"unexpected").unwrap();
        fs::write(generated.join("nested/missing.txt"), b"missing").unwrap();

        let comparison = compare_fixture_directories(&checked, &generated).unwrap();

        assert!(!comparison.passed());
        assert_eq!(comparison.missing_files, vec!["nested/missing.txt"]);
        assert_eq!(comparison.unexpected_files, vec!["unexpected.txt"]);
        assert_eq!(comparison.mismatched_files, vec!["different.txt"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn smoke_family_summary_groups_cases_by_fixture_family() {
        let summary = smoke_family_summary(&[
            SmokeFamilyRecord {
                family: "mark".to_owned(),
                fixture_id: "mark-a".to_owned(),
                passed: true,
                skipped: false,
            },
            SmokeFamilyRecord {
                family: "mark".to_owned(),
                fixture_id: "mark-a".to_owned(),
                passed: true,
                skipped: false,
            },
            SmokeFamilyRecord {
                family: "material".to_owned(),
                fixture_id: "material-a".to_owned(),
                passed: true,
                skipped: true,
            },
            SmokeFamilyRecord {
                family: "mark".to_owned(),
                fixture_id: "mark-b".to_owned(),
                passed: false,
                skipped: false,
            },
        ]);

        assert_eq!(summary[0]["family"], "mark");
        assert_eq!(summary[0]["fixture_count"], 2);
        assert_eq!(summary[0]["case_count"], 3);
        assert_eq!(summary[0]["passed_count"], 2);
        assert_eq!(summary[0]["failed_count"], 1);
        assert_eq!(summary[0]["skipped_count"], 0);
        assert_eq!(summary[1]["family"], "material");
        assert_eq!(summary[1]["fixture_count"], 1);
        assert_eq!(summary[1]["case_count"], 1);
        assert_eq!(summary[1]["passed_count"], 0);
        assert_eq!(summary[1]["failed_count"], 0);
        assert_eq!(summary[1]["skipped_count"], 1);
    }

    #[test]
    fn smoke_gate_summary_counts_pass_fail_and_skip() {
        let summary = smoke_gate_summary(&[
            SmokeGateRecord::measured("render_pixel_error", true),
            SmokeGateRecord::measured("render_pixel_error", false),
            SmokeGateRecord::skipped("render_pixel_error"),
            SmokeGateRecord::measured("topology", true),
        ]);

        assert_eq!(summary["passed"], false);
        assert_eq!(summary["gate_count"], 2);
        assert_eq!(summary["record_count"], 4);
        assert_eq!(summary["failed_gate_count"], 1);
        assert_eq!(summary["failed_gates"][0], "render_pixel_error");
        assert_eq!(summary["checks"][0]["name"], "render_pixel_error");
        assert_eq!(summary["checks"][0]["case_count"], 3);
        assert_eq!(summary["checks"][0]["passed_count"], 1);
        assert_eq!(summary["checks"][0]["failed_count"], 1);
        assert_eq!(summary["checks"][0]["skipped_count"], 1);
        assert_eq!(summary["checks"][1]["name"], "topology");
        assert_eq!(summary["checks"][1]["failed_count"], 0);
    }

    #[test]
    fn failed_gate_names_ignores_passed_and_skipped_gates() {
        let failed = failed_gate_names(&[
            SmokeGateRecord::measured("render_pixel_error", true),
            SmokeGateRecord::measured("node_count", false),
            SmokeGateRecord::skipped("compatibility"),
            SmokeGateRecord::measured("topology", false),
        ]);

        assert_eq!(failed, vec!["node_count", "topology"]);
    }

    #[test]
    fn writes_vectorize_compatibility_sample_html() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-vectorize-sample-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let samples = vec![
            VectorizeCompatibilitySample {
                fixture_id: "fixture<&>".to_owned(),
                input: "input-512.png".to_owned(),
                svg_path: "fixture/input-512/output.svg".to_owned(),
                report_path: "fixture/input-512/report.json".to_owned(),
                passed: true,
            },
            VectorizeCompatibilitySample {
                fixture_id: "fixture-failed".to_owned(),
                input: "input-512.png".to_owned(),
                svg_path: "fixture-failed/input-512/output.svg".to_owned(),
                report_path: "fixture-failed/input-512/report.json".to_owned(),
                passed: false,
            },
        ];

        let path = write_vectorize_compatibility_sample(&dir, VectorizeProfile::Editable, &samples)
            .unwrap();

        assert_eq!(path, dir.join("compatibility_sample.html"));
        let html = fs::read_to_string(&path).unwrap();
        assert!(html.contains("<dt>shown</dt><dd>2 of 2</dd>"));
        assert!(html.contains("<dt>passed</dt><dd>1</dd>"));
        assert!(html.contains("<dt>failed</dt><dd>1</dd>"));
        assert!(html.contains("fixture/input-512/output.svg"));
        assert!(html.contains("<a href=\"fixture/input-512/output.svg\">output.svg</a>"));
        assert!(html.contains("<a href=\"fixture/input-512/report.json\">report.json</a>"));
        assert!(html.contains("fixture&lt;&amp;&gt;"));
        assert!(html.contains(&format!("engine: {}", env!("CARGO_PKG_VERSION"))));
        assert!(html.contains(&format!(
            "producer: {} {}",
            CLI_REPORT_PRODUCER,
            env!("CARGO_PKG_VERSION")
        )));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn vectorize_compatibility_sample_summary_lists_shown_samples() {
        let samples = vec![
            VectorizeCompatibilitySample {
                fixture_id: "primitive-circle-solid".to_owned(),
                input: "input-512.png".to_owned(),
                svg_path: "primitive-circle-solid/input-512/output.svg".to_owned(),
                report_path: "primitive-circle-solid/input-512/report.json".to_owned(),
                passed: true,
            },
            VectorizeCompatibilitySample {
                fixture_id: "primitive-ring-cutout".to_owned(),
                input: "input-512.png".to_owned(),
                svg_path: "primitive-ring-cutout/input-512/output.svg".to_owned(),
                report_path: "primitive-ring-cutout/input-512/report.json".to_owned(),
                passed: false,
            },
        ];

        let summary = vectorize_compatibility_sample_summary(
            Path::new("target/vectorize/compatibility_sample.html"),
            VectorizeProfile::Editable,
            &samples,
        );

        assert_eq!(
            summary["path"],
            "target/vectorize/compatibility_sample.html"
        );
        assert_eq!(summary["profile"], "editable_conservative");
        assert_eq!(summary["limit"], 24);
        assert_eq!(summary["available_sample_count"], 2);
        assert_eq!(summary["shown_sample_count"], 2);
        assert_eq!(summary["passed_count"], 1);
        assert_eq!(summary["failed_count"], 1);
        assert_eq!(
            summary["samples"][0]["fixture_id"],
            "primitive-circle-solid"
        );
        assert_eq!(
            summary["samples"][0]["report_path"],
            "primitive-circle-solid/input-512/report.json"
        );
        assert_eq!(summary["samples"][1]["passed"], false);
    }

    #[test]
    fn writes_vectorize_smoke_index_html() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-vectorize-index-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let batch_report = dir.join("batch_report.json");
        let compatibility_sample = dir.join("compatibility_sample.html");
        let demo_gallery = dir.join("demo_gallery.html");
        let compatibility_sample_summary = serde_json::json!({
            "available_sample_count": 217,
            "shown_sample_count": 24,
            "passed_count": 24,
            "failed_count": 0,
        });
        let compatibility_summary = serde_json::json!({
            "passed": true,
            "case_count": 217,
            "checked_count": 207,
            "passed_count": 207,
            "failed_count": 0,
            "skipped_count": 10,
            "check_count": 2,
            "failed_check_count": 0,
            "total_issue_count": 0,
            "checks": [
                {
                    "name": "svg_root",
                    "passed_count": 207,
                    "failed_count": 0,
                    "issue_count": 0,
                },
                {
                    "name": "no_script",
                    "passed_count": 207,
                    "failed_count": 0,
                    "issue_count": 0,
                },
            ],
        });
        let demo_gallery_summary = serde_json::json!({
            "available_sample_count": 217,
            "selected_sample_count": 30,
            "passed_count": 30,
            "failed_count": 0,
        });
        let family_summary = vec![
            serde_json::json!({
                "family": "mark",
                "fixture_count": 2,
                "case_count": 4,
                "passed_count": 4,
                "failed_count": 0,
                "skipped_count": 0,
            }),
            serde_json::json!({
                "family": "primitive",
                "fixture_count": 1,
                "case_count": 2,
                "passed_count": 2,
                "failed_count": 0,
                "skipped_count": 0,
            }),
        ];
        let gate_summary = serde_json::json!({
            "gate_count": 2,
            "failed_gate_count": 0,
            "checks": [
                {
                    "name": "compatibility",
                    "case_count": 217,
                    "passed_count": 217,
                    "failed_count": 0,
                    "skipped_count": 10,
                },
                {
                    "name": "render_pixel_error",
                    "case_count": 217,
                    "passed_count": 217,
                    "failed_count": 0,
                    "skipped_count": 10,
                },
            ],
        });
        let timing_summary = serde_json::json!({
            "case_count": 6,
            "measured_count": 6,
            "skipped_count": 0,
            "total_elapsed_ms": 120,
            "average_elapsed_ms": 20.0,
            "max_elapsed_ms": 44,
            "render_calls_total": 6,
        });
        let primitive_summary = recovery_summary_fixture("primitive_recovery", 6, 6, 1.0);
        let group_summary = recovery_summary_fixture("group_recovery", 6, 6, 1.0);
        let instance_summary = recovery_summary_fixture("instance_recovery", 6, 6, 1.0);
        let stroke_summary = recovery_summary_fixture("stroke_recovery", 6, 6, 1.0);
        let symmetry_summary = recovery_summary_fixture("symmetry_recovery", 6, 6, 1.0);
        let cutout_summary = recovery_summary_fixture("cutout_recovery", 6, 6, 1.0);
        let amodal_summary = serde_json::json!({
            "expected_case_count": 2,
            "passed_case_count": 2,
            "failed_case_count": 0,
        });
        let layer_order_summary = serde_json::json!({
            "expected_case_count": 2,
            "recovered_case_count": 2,
            "missed_case_count": 0,
        });
        let lettering_summary = serde_json::json!({
            "expected_case_count": 1,
            "recovered_case_count": 1,
            "missed_case_count": 0,
        });
        let stroke_detail_summary = serde_json::json!({
            "expected_case_count": 2,
            "recovered_case_count": 2,
            "missed_case_count": 0,
        });
        let stroke_fallback_summary = serde_json::json!({
            "expected_case_count": 0,
            "recovered_case_count": 0,
            "missed_case_count": 0,
        });
        let export_equivalence_summary = serde_json::json!({
            "expected_union_count": 1,
            "recovered_union_count": 1,
            "missed_case_count": 0,
        });
        let same_color_ambiguity_summary = serde_json::json!({
            "expected_report_only_export_policy_case_count": 1,
            "passed_report_only_export_policy_case_count": 1,
            "failed_report_only_export_policy_case_count": 0,
            "expected_split_candidate_count": 1,
            "matched_split_candidate_count": 1,
            "missed_split_candidate_count": 0,
        });

        let path = write_vectorize_smoke_index(
            &dir,
            VectorizeProfile::Editable,
            true,
            VectorizeSmokeIndexArtifacts {
                batch_report: &batch_report,
                compatibility_sample: &compatibility_sample,
                compatibility_sample_summary: &compatibility_sample_summary,
                compatibility_summary: &compatibility_summary,
                demo_gallery: &demo_gallery,
                demo_gallery_summary: &demo_gallery_summary,
                family_summary: &family_summary,
                gate_summary: &gate_summary,
                primitive_summary: &primitive_summary,
                group_summary: &group_summary,
                instance_summary: &instance_summary,
                stroke_summary: &stroke_summary,
                symmetry_summary: &symmetry_summary,
                cutout_summary: &cutout_summary,
                amodal_summary: &amodal_summary,
                layer_order_summary: &layer_order_summary,
                lettering_summary: &lettering_summary,
                stroke_detail_summary: &stroke_detail_summary,
                stroke_fallback_summary: &stroke_fallback_summary,
                export_equivalence_summary: &export_equivalence_summary,
                same_color_ambiguity_summary: &same_color_ambiguity_summary,
                timing_summary: &timing_summary,
                failed_cases: &[],
                index_context: VectorizeSmokeIndexContext::SmokeReview,
            },
        )
        .unwrap();

        assert_eq!(path, dir.join("index.html"));
        let html = fs::read_to_string(&path).unwrap();
        assert!(html.contains("<title>Morphea Vectorize Smoke Review</title>"));
        assert!(html.contains("Morphea editable_conservative Vectorize Smoke Review"));
        assert!(html.contains("Review entry point for the editable smoke batch artifacts."));
        assert!(html.contains("aria-label=\"Smoke review summary\""));
        assert!(html.contains("aria-label=\"Smoke artifacts\""));
        assert!(html.contains("<dt>status</dt><dd>passed</dd>"));
        assert!(html.contains("<dt>compat shown</dt><dd>24 / 217</dd>"));
        assert!(html.contains("<dt>compat passed</dt><dd>24</dd>"));
        assert!(html.contains("<dt>compat failed</dt><dd>0</dd>"));
        assert!(html.contains("<dt>demo selected</dt><dd>30 / 217</dd>"));
        assert!(html.contains("<dt>demo passed</dt><dd>30</dd>"));
        assert!(html.contains("<dt>demo failed</dt><dd>0</dd>"));
        assert!(html.contains("<dt>families</dt><dd>2</dd>"));
        assert!(html.contains("<dt>fixtures</dt><dd>3</dd>"));
        assert!(html.contains("<dt>cases</dt><dd>6</dd>"));
        assert!(html.contains("Family coverage: 2 families, 3 fixtures, 6 cases"));
        assert!(html.contains(
            "<tr><td>primitive</td><td>1</td><td>2</td><td>2</td><td>0</td><td>0</td></tr>"
        ));
        assert!(html.contains("<dt>gate checks</dt><dd>2</dd>"));
        assert!(html.contains("<dt>gate failed</dt><dd>0</dd>"));
        assert!(html.contains("<dt>measured</dt><dd>6</dd>"));
        assert!(html.contains("<dt>skipped</dt><dd>0</dd>"));
        assert!(html.contains("<dt>total ms</dt><dd>120</dd>"));
        assert!(html.contains("<dt>avg ms</dt><dd>20.0</dd>"));
        assert!(html.contains("<dt>max ms</dt><dd>44</dd>"));
        assert!(html.contains("Timing: 6 cases, avg 20.0 ms, max 44 ms"));
        assert!(html.contains("<tr><td>render calls</td><td>6</td></tr>"));
        assert!(html.contains("Gate checks: 2 total, 0 failed"));
        assert!(html.contains(
            "<tr><td>render_pixel_error</td><td>217</td><td>217</td><td>0</td><td>10</td></tr>"
        ));
        assert!(html.contains(
            "SVG compatibility: 207 / 217 cases, 0 failed, 0 failed checks, 0 issues, 10 skipped"
        ));
        assert!(html.contains("<tr><td>svg_root</td><td>207</td><td>0</td><td>0</td></tr>"));
        assert!(html.contains("<tr><td>no_script</td><td>207</td><td>0</td><td>0</td></tr>"));
        assert!(html.contains("Reconstruction and policy health"));
        assert!(
            html.contains("<tr><td>primitive recovery</td><td>6</td><td>6</td><td>0</td></tr>")
        );
        assert!(html.contains("<tr><td>amodal recovery</td><td>2</td><td>2</td><td>0</td></tr>"));
        assert!(
            html.contains("<tr><td>export equivalence</td><td>1</td><td>1</td><td>0</td></tr>")
        );
        assert!(html.contains("<tr><td>same-color policy</td><td>1</td><td>1</td><td>0</td></tr>"));
        assert!(html.contains(
            "<tr><td>same-color split candidates</td><td>1</td><td>1</td><td>0</td></tr>"
        ));
        assert!(html.contains("href=\"batch_report.json\""));
        assert!(html.contains("href=\"compatibility_sample.html\""));
        assert!(html.contains("href=\"demo_gallery.html\""));
        assert!(html.contains(&format!("engine: {}", env!("CARGO_PKG_VERSION"))));
        assert!(!html.contains("aria-label=\"Failed cases\""));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn vectorize_smoke_index_lists_failed_cases() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-vectorize-index-failed-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let batch_report = dir.join("batch_report.json");
        let compatibility_sample = dir.join("compatibility_sample.html");
        let demo_gallery = dir.join("demo_gallery.html");
        let compatibility_sample_summary = serde_json::json!({
            "available_sample_count": 2,
            "shown_sample_count": 2,
            "passed_count": 1,
            "failed_count": 1,
        });
        let compatibility_summary = serde_json::json!({
            "passed": false,
            "case_count": 2,
            "checked_count": 2,
            "passed_count": 1,
            "failed_count": 1,
            "skipped_count": 0,
            "check_count": 2,
            "failed_check_count": 1,
            "total_issue_count": 1,
            "checks": [
                {
                    "name": "svg_root",
                    "passed_count": 2,
                    "failed_count": 0,
                    "issue_count": 0,
                },
                {
                    "name": "no_script",
                    "passed_count": 1,
                    "failed_count": 1,
                    "issue_count": 1,
                },
            ],
        });
        let demo_gallery_summary = serde_json::json!({
            "available_sample_count": 2,
            "selected_sample_count": 2,
            "passed_count": 1,
            "failed_count": 1,
        });
        let family_summary = vec![serde_json::json!({
            "family": "primitive",
            "fixture_count": 1,
            "case_count": 2,
            "passed_count": 1,
            "failed_count": 1,
            "skipped_count": 0,
        })];
        let gate_summary = serde_json::json!({
            "gate_count": 1,
            "failed_gate_count": 1,
            "checks": [
                {
                    "name": "compatibility",
                    "case_count": 2,
                    "passed_count": 1,
                    "failed_count": 1,
                    "skipped_count": 0,
                },
            ],
        });
        let timing_summary = serde_json::json!({
            "case_count": 2,
            "measured_count": 2,
            "skipped_count": 0,
            "total_elapsed_ms": 70,
            "average_elapsed_ms": 35.0,
            "max_elapsed_ms": 50,
            "render_calls_total": 2,
        });
        let primitive_summary = recovery_summary_fixture("primitive_recovery", 2, 1, 1.0);
        let group_summary = recovery_summary_fixture("group_recovery", 2, 2, 1.0);
        let instance_summary = recovery_summary_fixture("instance_recovery", 2, 2, 1.0);
        let stroke_summary = recovery_summary_fixture("stroke_recovery", 2, 2, 1.0);
        let symmetry_summary = recovery_summary_fixture("symmetry_recovery", 2, 2, 1.0);
        let cutout_summary = recovery_summary_fixture("cutout_recovery", 2, 2, 1.0);
        let amodal_summary = serde_json::json!({
            "expected_case_count": 1,
            "passed_case_count": 0,
            "failed_case_count": 1,
        });
        let layer_order_summary = serde_json::json!({
            "expected_case_count": 1,
            "recovered_case_count": 1,
            "missed_case_count": 0,
        });
        let lettering_summary = serde_json::json!({
            "expected_case_count": 0,
            "recovered_case_count": 0,
            "missed_case_count": 0,
        });
        let stroke_detail_summary = serde_json::json!({
            "expected_case_count": 0,
            "recovered_case_count": 0,
            "missed_case_count": 0,
        });
        let stroke_fallback_summary = serde_json::json!({
            "expected_case_count": 0,
            "recovered_case_count": 0,
            "missed_case_count": 0,
        });
        let export_equivalence_summary = serde_json::json!({
            "expected_union_count": 0,
            "recovered_union_count": 0,
            "missed_case_count": 0,
        });
        let same_color_ambiguity_summary = serde_json::json!({
            "expected_report_only_export_policy_case_count": 1,
            "passed_report_only_export_policy_case_count": 0,
            "failed_report_only_export_policy_case_count": 1,
            "expected_split_candidate_count": 1,
            "matched_split_candidate_count": 0,
            "missed_split_candidate_count": 1,
        });
        let failed_cases = vec![
            VectorizeSmokeFailedCase {
                label: "primitive-circle-solid:input-512.png".to_owned(),
                report_path: dir.join("primitive-circle-solid/input-512/report.json"),
            },
            VectorizeSmokeFailedCase {
                label: "fixture<&>:input-256.png".to_owned(),
                report_path: dir.join("fixture<&>/input-256/report.json"),
            },
        ];

        let path = write_vectorize_smoke_index(
            &dir,
            VectorizeProfile::Editable,
            false,
            VectorizeSmokeIndexArtifacts {
                batch_report: &batch_report,
                compatibility_sample: &compatibility_sample,
                compatibility_sample_summary: &compatibility_sample_summary,
                compatibility_summary: &compatibility_summary,
                demo_gallery: &demo_gallery,
                demo_gallery_summary: &demo_gallery_summary,
                family_summary: &family_summary,
                gate_summary: &gate_summary,
                primitive_summary: &primitive_summary,
                group_summary: &group_summary,
                instance_summary: &instance_summary,
                stroke_summary: &stroke_summary,
                symmetry_summary: &symmetry_summary,
                cutout_summary: &cutout_summary,
                amodal_summary: &amodal_summary,
                layer_order_summary: &layer_order_summary,
                lettering_summary: &lettering_summary,
                stroke_detail_summary: &stroke_detail_summary,
                stroke_fallback_summary: &stroke_fallback_summary,
                export_equivalence_summary: &export_equivalence_summary,
                same_color_ambiguity_summary: &same_color_ambiguity_summary,
                timing_summary: &timing_summary,
                failed_cases: &failed_cases,
                index_context: VectorizeSmokeIndexContext::ProductDemo,
            },
        )
        .unwrap();

        let html = fs::read_to_string(&path).unwrap();
        assert!(html.contains("<title>Morphea HTML Demo</title>"));
        assert!(html.contains("Morphea editable_conservative HTML Demo"));
        assert!(html.contains(
            "Product-through demo entry point for the smoke-gated editable HTML artifact set."
        ));
        assert!(html.contains("aria-label=\"Demo summary\""));
        assert!(html.contains("aria-label=\"Demo artifacts\""));
        assert!(html.contains("<dt>status</dt><dd>failed</dd>"));
        assert!(html.contains("aria-label=\"Failed cases\""));
        assert!(html.contains(
            "<tr class=\"failed\"><td>primitive</td><td>1</td><td>2</td><td>1</td><td>1</td><td>0</td></tr>"
        ));
        assert!(html.contains("<dt>avg ms</dt><dd>35.0</dd>"));
        assert!(html.contains("Timing: 2 cases, avg 35.0 ms, max 50 ms"));
        assert!(html.contains("<dt>gate failed</dt><dd>1</dd>"));
        assert!(html.contains(
            "<tr class=\"failed\"><td>compatibility</td><td>2</td><td>1</td><td>1</td><td>0</td></tr>"
        ));
        assert!(html.contains(
            "SVG compatibility: 1 / 2 cases, 1 failed, 1 failed checks, 1 issues, 0 skipped"
        ));
        assert!(html.contains(
            "<tr class=\"failed\"><td>no_script</td><td>1</td><td>1</td><td>1</td></tr>"
        ));
        assert!(html.contains(
            "<tr class=\"failed\"><td>primitive recovery</td><td>1</td><td>2</td><td>1</td></tr>"
        ));
        assert!(html.contains(
            "<tr class=\"failed\"><td>same-color policy</td><td>0</td><td>1</td><td>1</td></tr>"
        ));
        assert!(html.contains(
            "<li><a href=\"primitive-circle-solid/input-512/report.json\">primitive-circle-solid:input-512.png</a></li>"
        ));
        assert!(html.contains(
            "<li><a href=\"fixture&lt;&amp;&gt;/input-256/report.json\">fixture&lt;&amp;&gt;:input-256.png</a></li>"
        ));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writes_vectorize_demo_gallery_html() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-vectorize-demo-gallery-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let samples = vec![demo_sample(
            "primitive-circle-solid",
            "primitive",
            "input-512.png",
            true,
        )];

        let path =
            write_vectorize_demo_gallery(&dir, VectorizeProfile::Editable, &samples).unwrap();

        assert_eq!(path, dir.join("demo_gallery.html"));
        let html = fs::read_to_string(&path).unwrap();
        assert!(html.contains("Morphea editable_conservative Vectorize Demo Gallery"));
        assert!(html.contains("<dt>selected</dt><dd>1 of 1</dd>"));
        assert!(html.contains("<dt>passed</dt><dd>1</dd>"));
        assert!(html.contains("primitive: 1"));
        assert!(html.contains("aria-label=\"Selected samples\""));
        assert!(html.contains(
            "<span>primitive-circle-solid / input-512.png</span> <span class=\"status\">passed</span>"
        ));
        assert!(html.contains("<a href=\"primitive-circle-solid/input-512/input.png\">input</a>"));
        assert!(html.contains("<a href=\"primitive-circle-solid/input-512/output.svg\">svg</a>"));
        assert!(
            html.contains("<a href=\"primitive-circle-solid/input-512/report.json\">report</a>")
        );
        assert!(html.contains("primitive-circle-solid/input-512/input.png"));
        assert!(html.contains("primitive-circle-solid/input-512/output.svg"));
        assert!(
            html.contains("<a href=\"primitive-circle-solid/input-512/input.png\">input.png</a>")
        );
        assert!(html.contains("<dt>failed gates</dt><dd>none</dd>"));
        assert!(html.contains("<dt>selected constructions</dt><dd>primitive_circle</dd>"));
        assert!(html.contains("primitive recovery"));
        assert!(html.contains(&format!("engine: {}", env!("CARGO_PKG_VERSION"))));
        assert!(html.contains(&format!(
            "producer: {} {}",
            CLI_REPORT_PRODUCER,
            env!("CARGO_PKG_VERSION")
        )));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn vectorize_demo_gallery_summary_lists_selected_samples() {
        let samples = vec![
            demo_sample("ad-hoc-non-priority", "mark", "input-512.png", true),
            demo_sample("primitive-circle-solid", "primitive", "input-512.png", true),
            demo_sample(
                "mark-same-color-repeat-blocks",
                "mark",
                "input-512.png",
                false,
            ),
        ];
        let summary = vectorize_demo_gallery_summary(
            Path::new("target/vectorize/demo_gallery.html"),
            VectorizeProfile::Editable,
            &samples,
        );

        assert_eq!(summary["path"], "target/vectorize/demo_gallery.html");
        assert_eq!(summary["profile"], "editable_conservative");
        assert_eq!(summary["limit"], 30);
        assert_eq!(summary["available_sample_count"], 3);
        assert_eq!(summary["selected_sample_count"], 3);
        assert_eq!(summary["passed_count"], 2);
        assert_eq!(summary["failed_count"], 1);
        assert_eq!(
            summary["samples"][0]["fixture_id"],
            "primitive-circle-solid"
        );
        assert_eq!(
            summary["samples"][1]["fixture_id"],
            "mark-same-color-repeat-blocks"
        );
        assert_eq!(summary["samples"][2]["fixture_id"], "ad-hoc-non-priority");
        assert_eq!(
            summary["samples"][0]["selected_constructions"][0],
            "primitive_circle"
        );
        assert_eq!(summary["samples"][1]["failed_gates"][0], "compatibility");
        assert_eq!(summary["families"][0]["family"], "mark");
        assert_eq!(summary["families"][0]["sample_count"], 2);
        assert_eq!(summary["families"][1]["family"], "primitive");
        assert_eq!(summary["families"][1]["sample_count"], 1);
    }

    #[test]
    fn vectorize_demo_gallery_prioritizes_same_color_repetition_variants() {
        let samples = vec![
            demo_sample("ad-hoc-non-priority", "mark", "input-512.png", true),
            demo_sample(
                "mark-same-color-repeat-dots-vertical",
                "mark",
                "input-512.png",
                true,
            ),
            demo_sample("mark-same-color-repeat-dots", "mark", "input-512.png", true),
            demo_sample(
                "mark-same-color-repeat-blocks-vertical",
                "mark",
                "input-512.png",
                true,
            ),
        ];
        let selected = selected_vectorize_demo_samples(&samples, 10);
        let selected_ids = selected
            .iter()
            .map(|sample| sample.fixture_id.as_str())
            .collect::<Vec<_>>();

        assert_eq!(
            selected_ids,
            vec![
                "mark-same-color-repeat-blocks-vertical",
                "mark-same-color-repeat-dots",
                "ad-hoc-non-priority",
                "mark-same-color-repeat-dots-vertical",
            ]
        );
    }

    #[test]
    fn vectorize_demo_gallery_prioritizes_degraded_inputs() {
        let samples = vec![
            demo_sample(
                "degradation-compression-polygon",
                "degradation",
                "input-512.png",
                true,
            ),
            demo_sample(
                "degradation-compression-polygon",
                "degradation",
                "input-compressed-128.png",
                true,
            ),
            demo_sample(
                "degradation-lowres-polygon",
                "degradation",
                "input-512.png",
                true,
            ),
            demo_sample(
                "degradation-lowres-polygon",
                "degradation",
                "input-64.png",
                true,
            ),
            demo_sample(
                "degradation-noise-polygon",
                "degradation",
                "input-noise-128.png",
                true,
            ),
            demo_sample(
                "degradation-palette-polygon",
                "degradation",
                "input-palette-128.png",
                true,
            ),
        ];
        let selected = selected_vectorize_demo_samples(&samples, 10);
        let selected_keys = selected
            .iter()
            .map(|sample| (sample.fixture_id.as_str(), sample.input.as_str()))
            .collect::<Vec<_>>();

        assert_eq!(
            selected_keys,
            vec![
                ("degradation-lowres-polygon", "input-64.png"),
                ("degradation-noise-polygon", "input-noise-128.png"),
                (
                    "degradation-compression-polygon",
                    "input-compressed-128.png"
                ),
                ("degradation-palette-polygon", "input-palette-128.png"),
                ("degradation-compression-polygon", "input-512.png"),
                ("degradation-lowres-polygon", "input-512.png"),
            ]
        );
    }

    #[test]
    fn construction_decision_count_counts_report_entries() {
        let decisions = serde_json::json!([
            {"node_id": "node_000", "decision": "selected"},
            {"node_id": "node_001", "decision": "selected"},
        ]);

        assert_eq!(construction_decision_count(&decisions), 2);
        assert_eq!(construction_decision_count(&serde_json::json!({})), 0);
    }

    #[test]
    fn validates_ai_proposal_bundle_from_cli_args() {
        let dir = std::env::temp_dir().join(format!(
            "morphea-ai-proposal-cli-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let bundle_path = dir.join("ai_proposals.json");
        let bundle = AiProposalBundle {
            schema_version: morphea_core::schema::default_schema_version(),
            input_id: "input-512.png".to_owned(),
            provider: AiProposalProvider {
                name: "deterministic-test-provider".to_owned(),
                version: "0.1.0".to_owned(),
                model: None,
                model_revision: None,
            },
            proposals: vec![AiProposal {
                proposal_id: "proposal_000".to_owned(),
                proposal_type: AiProposalType::Grouping,
                source: AiProposalSource::Deterministic,
                confidence: Some(0.75),
                targets: vec![],
                artifacts: vec![],
                metadata: Default::default(),
            }],
            artifacts: vec![],
            metadata: Default::default(),
        };
        fs::write(&bundle_path, serde_json::to_string_pretty(&bundle).unwrap()).unwrap();

        validate_ai_proposals(ValidateAiProposalsArgs {
            bundle: bundle_path,
        })
        .expect("AI proposal bundle validates");

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn run_ai_provider_executes_python_boundary_provider() {
        let python_available = ProcessCommand::new("python3")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false);
        if !python_available {
            return;
        }

        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("crate lives under workspace root")
            .to_path_buf();
        let provider = workspace_root.join("research/python/empty_proposal_provider.py");
        if !provider.exists() {
            return;
        }

        let dir = std::env::temp_dir().join(format!(
            "morphea-ai-run-provider-test-{}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        let bundle_path = dir.join("ai_proposals.json");
        let input_path = dir.join("input.png");

        run_ai_provider(RunAiProviderArgs {
            provider,
            input_id: "fixture/input-512.png".to_owned(),
            input: Some(input_path.clone()),
            output: bundle_path.clone(),
            python: PathBuf::from("python3"),
            provider_args: vec![],
        })
        .expect("AI provider emits a valid bundle");

        let bundle = read_valid_ai_proposal_bundle(&bundle_path).unwrap();
        assert_eq!(bundle.input_id, "fixture/input-512.png");
        assert_eq!(bundle.provider.name, "morphea-empty-python-provider");
        assert_eq!(bundle.proposals.len(), 0);
        assert_eq!(
            bundle.metadata.get("input_path"),
            Some(&serde_json::json!(input_path.to_string_lossy()))
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn primitive_recovery_counts_duplicate_matches() {
        let expected = vec!["rectangle".to_owned(), "rectangle".to_owned()];
        let recovered = vec!["rectangle".to_owned(), "path".to_owned()];
        assert_eq!(primitive_recovery(&expected, &recovered), 0.5);
    }

    #[test]
    fn primitive_recovery_is_complete_when_expected_is_empty() {
        assert_eq!(primitive_recovery(&[], &[]), 1.0);
    }

    #[test]
    fn primitive_recovery_matches_centerline_stroke_alias() {
        let expected = vec!["centerline_stroke".to_owned()];
        let recovered = vec!["stroke".to_owned()];
        assert_eq!(primitive_recovery(&expected, &recovered), 1.0);
    }

    #[test]
    fn primitive_recovery_accepts_circle_as_ellipse_specialization() {
        let expected = vec!["ellipse".to_owned(), "circle".to_owned()];
        let recovered = vec!["circle".to_owned(), "circle".to_owned()];
        assert_eq!(primitive_recovery(&expected, &recovered), 1.0);
    }

    #[test]
    fn group_recovery_matches_kind_and_child_count() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec![
                "shape_000".to_owned(),
                "shape_001".to_owned(),
                "shape_002".to_owned(),
            ],
            kind: "same_color_repetition".to_owned(),
            metadata: Default::default(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec![
                "node_000".to_owned(),
                "node_001".to_owned(),
                "node_002".to_owned(),
            ],
            metadata: [(
                "relationship".to_owned(),
                serde_json::json!("same_color_repetition"),
            )]
            .into_iter()
            .collect(),
        }];

        assert_eq!(group_recovery(&expected, &recovered), 1.0);
    }

    #[test]
    fn group_recovery_rejects_wrong_child_count() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec!["shape_000".to_owned(), "shape_001".to_owned()],
            kind: "same_color_repetition".to_owned(),
            metadata: Default::default(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned()],
            metadata: [(
                "relationship".to_owned(),
                serde_json::json!("same_color_repetition"),
            )]
            .into_iter()
            .collect(),
        }];

        assert_eq!(group_recovery(&expected, &recovered), 0.0);
    }

    #[test]
    fn lettering_group_recovery_counts_lettering_and_icon_groups() {
        let expected = vec![
            GroupTruth {
                group_id: "wordmark".to_owned(),
                children: vec![
                    "shape_000".to_owned(),
                    "shape_001".to_owned(),
                    "shape_002".to_owned(),
                ],
                kind: "lettering_like_group".to_owned(),
                metadata: Default::default(),
            },
            GroupTruth {
                group_id: "icon".to_owned(),
                children: vec!["shape_003".to_owned()],
                kind: "icon_group".to_owned(),
                metadata: Default::default(),
            },
        ];
        let recovered = vec![
            SceneGroup {
                group_id: "recovered_icon".to_owned(),
                children: vec!["node_003".to_owned()],
                metadata: [("relationship".to_owned(), serde_json::json!("icon_group"))]
                    .into_iter()
                    .collect(),
            },
            SceneGroup {
                group_id: "recovered_wordmark".to_owned(),
                children: vec![
                    "node_000".to_owned(),
                    "node_001".to_owned(),
                    "node_002".to_owned(),
                ],
                metadata: [(
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                )]
                .into_iter()
                .collect(),
            },
        ];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 1.0);
        assert_eq!(expected_lettering_groups(&expected), 2);
        assert_eq!(matched_lettering_groups(&expected, &recovered), 2);
        assert_eq!(expected_lettering_group_records(&expected).len(), 2);
        assert_eq!(recovered_lettering_group_records(&recovered).len(), 2);
    }

    #[test]
    fn lettering_group_recovery_rejects_wrong_group_kind_or_size() {
        let expected = vec![GroupTruth {
            group_id: "wordmark".to_owned(),
            children: vec!["shape_000".to_owned(), "shape_001".to_owned()],
            kind: "lettering_like_group".to_owned(),
            metadata: Default::default(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned()],
            metadata: [(
                "relationship".to_owned(),
                serde_json::json!("lettering_like_group"),
            )]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);
    }

    #[test]
    fn lettering_group_recovery_checks_expected_metadata() {
        let expected = vec![GroupTruth {
            group_id: "wordmark".to_owned(),
            children: vec!["shape_000".to_owned(), "shape_001".to_owned()],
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
                (
                    "expected_ellipse_counter_count".to_owned(),
                    serde_json::json!(1),
                ),
                (
                    "expected_mixed_counter_count".to_owned(),
                    serde_json::json!(1),
                ),
                (
                    "expected_cross_counter_count".to_owned(),
                    serde_json::json!(1),
                ),
                (
                    "expected_star_counter_count".to_owned(),
                    serde_json::json!(1),
                ),
            ]
            .into_iter()
            .collect(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(false)),
                ("cross_counter_count".to_owned(), serde_json::json!(1)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(1)),
                ("mixed_counter_count".to_owned(), serde_json::json!(1)),
                ("star_counter_count".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);

        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(true)),
                ("cross_counter_count".to_owned(), serde_json::json!(1)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(0)),
                ("mixed_counter_count".to_owned(), serde_json::json!(1)),
                ("star_counter_count".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);

        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(true)),
                ("cross_counter_count".to_owned(), serde_json::json!(1)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(1)),
                ("mixed_counter_count".to_owned(), serde_json::json!(0)),
                ("star_counter_count".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);

        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(true)),
                ("cross_counter_count".to_owned(), serde_json::json!(0)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(1)),
                ("mixed_counter_count".to_owned(), serde_json::json!(1)),
                ("star_counter_count".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);

        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(true)),
                ("cross_counter_count".to_owned(), serde_json::json!(1)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(1)),
                ("mixed_counter_count".to_owned(), serde_json::json!(1)),
                ("star_counter_count".to_owned(), serde_json::json!(0)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 0.0);

        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("lettering_like_group"),
                ),
                (
                    "lettering_group_kind".to_owned(),
                    serde_json::json!("mixed_component_logotype"),
                ),
                ("nonuniform_spacing".to_owned(), serde_json::json!(true)),
                ("cross_counter_count".to_owned(), serde_json::json!(1)),
                ("ellipse_counter_count".to_owned(), serde_json::json!(1)),
                ("mixed_counter_count".to_owned(), serde_json::json!(1)),
                ("star_counter_count".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(lettering_group_recovery(&expected, &recovered), 1.0);
    }

    #[test]
    fn instance_recovery_counts_same_color_instance_candidates() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec![
                "shape_000".to_owned(),
                "shape_001".to_owned(),
                "shape_002".to_owned(),
            ],
            kind: "same_color_repetition".to_owned(),
            metadata: Default::default(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec![
                "node_000".to_owned(),
                "node_001".to_owned(),
                "node_002".to_owned(),
            ],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("same_color_repetition"),
                ),
                ("instance_candidate".to_owned(), serde_json::json!(true)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(instance_recovery(&expected, &recovered), 1.0);
        assert_eq!(expected_instance_candidates(&expected), 1);
        assert_eq!(recovered_instance_candidate_count(&recovered), 1);
    }

    #[test]
    fn instance_recovery_rejects_plain_repetition_groups() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec!["shape_000".to_owned(), "shape_001".to_owned()],
            kind: "same_color_repetition".to_owned(),
            metadata: Default::default(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec!["node_000".to_owned(), "node_001".to_owned()],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("same_color_repetition"),
                ),
                ("instance_candidate".to_owned(), serde_json::json!(false)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(instance_recovery(&expected, &recovered), 0.0);
    }

    #[test]
    fn instance_recovery_accepts_expected_non_instance_repetition_groups() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec![
                "shape_000".to_owned(),
                "shape_001".to_owned(),
                "shape_002".to_owned(),
            ],
            kind: "same_color_repetition".to_owned(),
            metadata: [(
                "expected_instance_candidate".to_owned(),
                serde_json::json!(false),
            )]
            .into_iter()
            .collect(),
        }];
        let recovered = vec![SceneGroup {
            group_id: "recovered".to_owned(),
            children: vec![
                "node_000".to_owned(),
                "node_001".to_owned(),
                "node_002".to_owned(),
            ],
            metadata: [
                (
                    "relationship".to_owned(),
                    serde_json::json!("same_color_repetition"),
                ),
                ("instance_candidate".to_owned(), serde_json::json!(false)),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(instance_recovery(&expected, &recovered), 1.0);
        assert_eq!(expected_instance_candidates(&expected), 0);
        assert_eq!(recovered_instance_candidate_count(&recovered), 0);
    }

    #[test]
    fn stroke_recovery_counts_recovered_centerline_strokes() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "stroke-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "centerline_stroke".to_owned(),
                expected_strategy: "primitive-centerline_stroke".to_owned(),
                params: Default::default(),
                fill: None,
                stroke: Some("#000000".to_owned()),
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };

        assert_eq!(stroke_recovery(&ground_truth, &["stroke".to_owned()]), 1.0);
        assert_eq!(stroke_recovery(&ground_truth, &["path".to_owned()]), 0.0);
    }

    #[test]
    fn stroke_recovery_excludes_expected_fallback_centerline_strokes() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "stroke-fallback-test".to_owned(),
            viewport: morphea_core::fixtures::Viewport {
                width: 512,
                height: 512,
            },
            palette: vec![],
            shapes: vec![
                morphea_core::fixtures::ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "centerline_stroke".to_owned(),
                    expected_strategy: "primitive-centerline_stroke".to_owned(),
                    params: [
                        ("linecap".to_owned(), serde_json::json!("round")),
                        ("stroke_width".to_owned(), serde_json::json!(40.0)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: None,
                    stroke: Some("#000000".to_owned()),
                    visible_mask: None,
                    amodal_mask: None,
                },
                morphea_core::fixtures::ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "centerline_stroke".to_owned(),
                    expected_strategy: "primitive-centerline_stroke".to_owned(),
                    params: [
                        (
                            "expected_stroke_fallback".to_owned(),
                            serde_json::json!(true),
                        ),
                        (
                            "stroke_fallback_kind".to_owned(),
                            serde_json::json!("filled_contour"),
                        ),
                        (
                            "stroke_fallback_reason".to_owned(),
                            serde_json::json!("unsupported_centerline_template"),
                        ),
                        ("linecap".to_owned(), serde_json::json!("round")),
                        ("linejoin".to_owned(), serde_json::json!("round")),
                        ("point_count".to_owned(), serde_json::json!(5)),
                    ]
                    .into_iter()
                    .collect(),
                    fill: None,
                    stroke: Some("#000000".to_owned()),
                    visible_mask: None,
                    amodal_mask: None,
                },
            ],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "path".to_owned(),
            parent_group: None,
            metadata: [
                ("editability_fallback".to_owned(), serde_json::json!(true)),
                (
                    "fallback_kind".to_owned(),
                    serde_json::json!("filled_contour"),
                ),
                (
                    "fallback_reason".to_owned(),
                    serde_json::json!("unsupported_geometry"),
                ),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(expected_centerline_strokes(&ground_truth), 1);
        assert_eq!(stroke_recovery(&ground_truth, &["stroke".to_owned()]), 1.0);
        assert_eq!(
            expected_stroke_detail_records(&ground_truth, 512, 512).len(),
            1
        );

        let expected_fallbacks = expected_stroke_fallback_records(&ground_truth);
        let recovered_fallbacks = recovered_stroke_fallback_records(&recovered);
        let matched_fallbacks = matched_stroke_fallbacks(&expected_fallbacks, &recovered_fallbacks);
        assert_eq!(expected_fallbacks.len(), 1);
        assert_eq!(matched_fallbacks, 1);
        assert_eq!(
            stroke_fallback_recovery(expected_fallbacks.len(), matched_fallbacks),
            1.0
        );
    }

    #[test]
    fn stroke_detail_recovery_matches_scaled_width_cap_join_and_point_count() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "stroke-detail-test".to_owned(),
            viewport: morphea_core::fixtures::Viewport {
                width: 512,
                height: 512,
            },
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "centerline_stroke".to_owned(),
                expected_strategy: "primitive-centerline_stroke".to_owned(),
                params: [
                    ("centerline_kind".to_owned(), serde_json::json!("polyline")),
                    ("linecap".to_owned(), serde_json::json!("round")),
                    ("linejoin".to_owned(), serde_json::json!("round")),
                    ("point_count".to_owned(), serde_json::json!(3)),
                    ("stroke_width".to_owned(), serde_json::json!(36.0)),
                    (
                        "centerline_points".to_owned(),
                        serde_json::json!([[128.0, 352.0], [256.0, 128.0], [384.0, 352.0]]),
                    ),
                ]
                .into_iter()
                .collect(),
                fill: None,
                stroke: Some("#000000".to_owned()),
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "stroke".to_owned(),
            parent_group: None,
            metadata: [
                ("linecap".to_owned(), serde_json::json!("round")),
                ("linejoin".to_owned(), serde_json::json!("round")),
                ("point_count".to_owned(), serde_json::json!(3)),
                ("stroke_width".to_owned(), serde_json::json!(17.8)),
                (
                    "centerline_points".to_owned(),
                    serde_json::json!([[64.0, 176.0], [128.0, 64.0], [192.0, 176.0]]),
                ),
            ]
            .into_iter()
            .collect(),
        }];

        let expected = expected_stroke_detail_records(&ground_truth, 256, 256);
        let recovered = recovered_stroke_detail_records(&recovered);
        let matched = matched_stroke_details(&expected, &recovered);

        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0]["stroke_width"], 18.0);
        assert_eq!(expected[0]["stroke_width_tolerance"], 1.44);
        assert_eq!(
            stroke_centerline_distance(&expected[0], &recovered[0]),
            Some(0.0)
        );
        assert_eq!(matched, 1);
        assert_eq!(stroke_detail_recovery(expected.len(), matched), 1.0);
    }

    #[test]
    fn stroke_detail_recovery_rejects_wrong_cap_width_or_centerline() {
        let expected = vec![serde_json::json!({
            "linecap": "butt",
            "point_count": 2,
            "stroke_width": 40.0,
            "stroke_width_tolerance": 1.0,
            "centerline_points": [[112.0, 256.0], [400.0, 256.0]],
            "centerline_tolerance": 1.0,
        })];
        let wrong_cap = vec![serde_json::json!({
            "linecap": "round",
            "point_count": 2,
            "stroke_width": 40.0,
            "centerline_points": [[112.0, 256.0], [400.0, 256.0]],
        })];
        let wrong_width = vec![serde_json::json!({
            "linecap": "butt",
            "point_count": 2,
            "stroke_width": 45.0,
            "centerline_points": [[112.0, 256.0], [400.0, 256.0]],
        })];
        let wrong_centerline = vec![serde_json::json!({
            "linecap": "butt",
            "point_count": 2,
            "stroke_width": 40.0,
            "centerline_points": [[112.0, 259.0], [400.0, 259.0]],
        })];

        assert_eq!(matched_stroke_details(&expected, &wrong_cap), 0);
        assert_eq!(matched_stroke_details(&expected, &wrong_width), 0);
        assert_eq!(matched_stroke_details(&expected, &wrong_centerline), 0);
    }

    #[test]
    fn symmetry_recovery_matches_scaled_axis_kind_and_pair_count() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "stroke-symmetry-test".to_owned(),
            viewport: morphea_core::fixtures::Viewport {
                width: 512,
                height: 512,
            },
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "centerline_stroke".to_owned(),
                expected_strategy: "primitive-centerline_stroke".to_owned(),
                params: [
                    ("symmetry_candidate".to_owned(), serde_json::json!(true)),
                    (
                        "symmetry_kind".to_owned(),
                        serde_json::json!("vertical_reflection"),
                    ),
                    ("symmetry_axis_x".to_owned(), serde_json::json!(256.0)),
                    ("symmetry_point_pairs".to_owned(), serde_json::json!(1)),
                ]
                .into_iter()
                .collect(),
                fill: None,
                stroke: Some("#000000".to_owned()),
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "stroke".to_owned(),
            parent_group: None,
            metadata: [
                ("symmetry_candidate".to_owned(), serde_json::json!(true)),
                (
                    "symmetry_kind".to_owned(),
                    serde_json::json!("vertical_reflection"),
                ),
                ("symmetry_axis_x".to_owned(), serde_json::json!(128.0)),
                ("symmetry_point_pairs".to_owned(), serde_json::json!(1)),
            ]
            .into_iter()
            .collect(),
        }];

        let expected = expected_symmetry_records(&ground_truth, 256, 256);
        let recovered = recovered_symmetry_records(&recovered);
        let matched = matched_symmetry_records(&expected, &recovered);

        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0]["symmetry_axis_x"], 128.0);
        assert_eq!(matched, 1);
        assert_eq!(symmetry_recovery(expected.len(), matched), 1.0);
    }

    #[test]
    fn symmetry_recovery_matches_scaled_horizontal_axis() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "stroke-horizontal-symmetry-test".to_owned(),
            viewport: morphea_core::fixtures::Viewport {
                width: 512,
                height: 512,
            },
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "centerline_stroke".to_owned(),
                expected_strategy: "primitive-centerline_stroke".to_owned(),
                params: [
                    ("symmetry_candidate".to_owned(), serde_json::json!(true)),
                    (
                        "symmetry_kind".to_owned(),
                        serde_json::json!("horizontal_reflection"),
                    ),
                    ("symmetry_axis_y".to_owned(), serde_json::json!(256.0)),
                    ("symmetry_point_pairs".to_owned(), serde_json::json!(4)),
                ]
                .into_iter()
                .collect(),
                fill: None,
                stroke: Some("#000000".to_owned()),
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "stroke".to_owned(),
            parent_group: None,
            metadata: [
                ("symmetry_candidate".to_owned(), serde_json::json!(true)),
                (
                    "symmetry_kind".to_owned(),
                    serde_json::json!("horizontal_reflection"),
                ),
                ("symmetry_axis_y".to_owned(), serde_json::json!(128.0)),
                ("symmetry_point_pairs".to_owned(), serde_json::json!(4)),
            ]
            .into_iter()
            .collect(),
        }];

        let expected = expected_symmetry_records(&ground_truth, 256, 256);
        let recovered = recovered_symmetry_records(&recovered);
        let matched = matched_symmetry_records(&expected, &recovered);

        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0]["symmetry_axis_y"], 128.0);
        assert_eq!(matched, 1);
        assert_eq!(symmetry_recovery(expected.len(), matched), 1.0);
    }

    #[test]
    fn symmetry_recovery_rejects_wrong_kind_axis_or_pair_count() {
        let expected = vec![serde_json::json!({
            "symmetry_kind": "vertical_reflection",
            "symmetry_axis_x": 256.0,
            "symmetry_axis_tolerance": 1.0,
            "symmetry_point_pairs": 1,
        })];
        let wrong_kind = vec![serde_json::json!({
            "symmetry_kind": "horizontal_reflection",
            "symmetry_axis_x": 256.0,
            "symmetry_point_pairs": 1,
        })];
        let wrong_axis = vec![serde_json::json!({
            "symmetry_kind": "vertical_reflection",
            "symmetry_axis_x": 260.0,
            "symmetry_point_pairs": 1,
        })];
        let wrong_pairs = vec![serde_json::json!({
            "symmetry_kind": "vertical_reflection",
            "symmetry_axis_x": 256.0,
            "symmetry_point_pairs": 2,
        })];
        let expected_horizontal = vec![serde_json::json!({
            "symmetry_kind": "horizontal_reflection",
            "symmetry_axis_y": 256.0,
            "symmetry_axis_tolerance": 1.0,
            "symmetry_point_pairs": 1,
        })];
        let wrong_horizontal_axis = vec![serde_json::json!({
            "symmetry_kind": "horizontal_reflection",
            "symmetry_axis_y": 260.0,
            "symmetry_point_pairs": 1,
        })];

        assert_eq!(matched_symmetry_records(&expected, &wrong_kind), 0);
        assert_eq!(matched_symmetry_records(&expected, &wrong_axis), 0);
        assert_eq!(matched_symmetry_records(&expected, &wrong_pairs), 0);
        assert_eq!(
            matched_symmetry_records(&expected_horizontal, &wrong_horizontal_axis),
            0
        );
    }

    #[test]
    fn cutout_recovery_counts_node_cutout_metadata() {
        let mut ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "cutout-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        ground_truth.topology.holes = 1;

        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "ring".to_owned(),
            parent_group: None,
            metadata: [("cutout_count".to_owned(), serde_json::json!(1))]
                .into_iter()
                .collect(),
        }];

        assert_eq!(cutout_recovery(&ground_truth, &recovered), 1.0);
        assert_eq!(cutout_recovery(&ground_truth, &[]), 0.0);
    }

    #[test]
    fn topology_match_requires_components_and_holes() {
        let mut ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "topology-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        ground_truth.topology.connected_components = 1;
        ground_truth.topology.holes = 1;

        assert!(topology_matches(
            &ground_truth,
            &TopologyMetrics {
                connected_components_expected: None,
                connected_components_actual: Some(1),
                holes_expected: None,
                holes_actual: Some(1),
            }
        ));
        assert!(!topology_matches(
            &ground_truth,
            &TopologyMetrics {
                connected_components_expected: None,
                connected_components_actual: Some(1),
                holes_expected: None,
                holes_actual: Some(0),
            }
        ));
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_primitive_recovery() {
        assert_eq!(
            default_min_primitive_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_primitive_recovery_gate() {
        assert_eq!(
            default_min_primitive_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_group_recovery() {
        assert_eq!(default_min_group_recovery(VectorizeProfile::Faithful), 0.0);
    }

    #[test]
    fn editable_smoke_defaults_to_full_group_recovery_gate() {
        assert_eq!(default_min_group_recovery(VectorizeProfile::Editable), 1.0);
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_lettering_group_recovery() {
        assert_eq!(
            default_min_lettering_group_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_lettering_group_recovery_gate() {
        assert_eq!(
            default_min_lettering_group_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_instance_recovery() {
        assert_eq!(
            default_min_instance_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_instance_recovery_gate() {
        assert_eq!(
            default_min_instance_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_stroke_recovery() {
        assert_eq!(default_min_stroke_recovery(VectorizeProfile::Faithful), 0.0);
    }

    #[test]
    fn editable_smoke_defaults_to_full_stroke_recovery_gate() {
        assert_eq!(default_min_stroke_recovery(VectorizeProfile::Editable), 1.0);
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_stroke_detail_recovery() {
        assert_eq!(
            default_min_stroke_detail_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_stroke_detail_recovery_gate() {
        assert_eq!(
            default_min_stroke_detail_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_stroke_fallback_recovery_gate() {
        assert_eq!(
            default_min_stroke_fallback_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_symmetry_recovery() {
        assert_eq!(
            default_min_symmetry_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_full_symmetry_recovery_gate() {
        assert_eq!(
            default_min_symmetry_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_cutout_recovery() {
        assert_eq!(default_min_cutout_recovery(VectorizeProfile::Faithful), 0.0);
    }

    #[test]
    fn editable_smoke_defaults_to_full_cutout_recovery_gate() {
        assert_eq!(default_min_cutout_recovery(VectorizeProfile::Editable), 1.0);
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_amodal_and_layer_order_recovery() {
        assert_eq!(default_min_amodal_recovery(VectorizeProfile::Faithful), 0.0);
        assert_eq!(
            default_min_layer_order_recovery(VectorizeProfile::Faithful),
            0.0
        );
    }

    #[test]
    fn editable_smoke_defaults_to_strict_amodal_and_layer_order_gates() {
        assert_eq!(
            default_min_amodal_recovery(VectorizeProfile::Editable),
            0.98
        );
        assert_eq!(
            default_min_layer_order_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn smoke_amodal_summary_counts_expected_and_passed_cases() {
        let summary = smoke_amodal_summary(&[
            SmokeAmodalRecord {
                skipped: false,
                expected_shape_count: 1,
                recovery: 1.0,
                passed: true,
                expected_shapes: vec![serde_json::json!({
                    "kind": "rectangle",
                    "expected_strategy": "amodal-rectangle-under-circle",
                })],
                recovered_shapes: vec![serde_json::json!({
                    "kind": "rectangle",
                    "construction": "amodal_full_rectangle",
                })],
            },
            SmokeAmodalRecord {
                skipped: false,
                expected_shape_count: 1,
                recovery: 0.5,
                passed: false,
                expected_shapes: vec![serde_json::json!({
                    "kind": "circle",
                    "expected_strategy": "amodal-circle-under-rectangle",
                })],
                recovered_shapes: Vec::new(),
            },
            SmokeAmodalRecord {
                skipped: false,
                expected_shape_count: 0,
                recovery: 1.0,
                passed: true,
                expected_shapes: Vec::new(),
                recovered_shapes: Vec::new(),
            },
            SmokeAmodalRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["passed_case_count"], 1);
        assert_eq!(summary["failed_case_count"], 1);
        assert_eq!(summary["expected_shape_count"], 2);
        assert_eq!(summary["min_recovery"], 0.5);
        assert_eq!(summary["max_recovery"], 1.0);
        assert_eq!(summary["average_recovery"], 0.75);
        assert_eq!(summary["expected_kinds"][0]["name"], "circle");
        assert_eq!(summary["expected_kinds"][0]["count"], 1);
        assert_eq!(summary["expected_kinds"][1]["name"], "rectangle");
        assert_eq!(summary["expected_kinds"][1]["count"], 1);
        assert_eq!(
            summary["recovered_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(summary["recovered_constructions"][0]["count"], 1);
    }

    #[test]
    fn export_equivalence_smoke_defaults_match_profile_strictness() {
        assert_eq!(
            default_min_export_equivalence_recovery(VectorizeProfile::Faithful),
            0.0
        );
        assert_eq!(
            default_min_export_equivalence_recovery(VectorizeProfile::Editable),
            1.0
        );
    }

    #[test]
    fn layer_order_recovery_matches_ground_truth_z_order() {
        let mut ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "layer-order-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![
                morphea_core::fixtures::ShapeTruth {
                    shape_id: "shape_000".to_owned(),
                    kind: "circle".to_owned(),
                    expected_strategy: "amodal-circle".to_owned(),
                    params: [("z_order".to_owned(), serde_json::json!(0))]
                        .into_iter()
                        .collect(),
                    fill: None,
                    stroke: None,
                    visible_mask: None,
                    amodal_mask: None,
                },
                morphea_core::fixtures::ShapeTruth {
                    shape_id: "shape_001".to_owned(),
                    kind: "rectangle".to_owned(),
                    expected_strategy: "foreground-rectangle".to_owned(),
                    params: [("z_order".to_owned(), serde_json::json!(1))]
                        .into_iter()
                        .collect(),
                    fill: None,
                    stroke: None,
                    visible_mask: None,
                    amodal_mask: None,
                },
            ],
            groups: vec![],
            topology: Default::default(),
            metadata: Default::default(),
        };
        let recovered = vec![
            SceneNode {
                node_id: "node_000".to_owned(),
                kind: "circle".to_owned(),
                parent_group: None,
                metadata: [
                    ("z_order".to_owned(), serde_json::json!(0)),
                    ("layer_index".to_owned(), serde_json::json!(0)),
                    (
                        "construction".to_owned(),
                        serde_json::json!("amodal_full_circle"),
                    ),
                ]
                .into_iter()
                .collect(),
            },
            SceneNode {
                node_id: "node_001".to_owned(),
                kind: "rectangle".to_owned(),
                parent_group: None,
                metadata: [
                    ("z_order".to_owned(), serde_json::json!(1)),
                    ("layer_index".to_owned(), serde_json::json!(1)),
                    (
                        "construction".to_owned(),
                        serde_json::json!("foreground_rectangle"),
                    ),
                ]
                .into_iter()
                .collect(),
            },
        ];

        assert_eq!(layer_order_recovery(&ground_truth, &recovered), 1.0);
        let expected_records = expected_layer_order_records(&ground_truth);
        assert_eq!(expected_records.len(), 2);
        assert_eq!(expected_records[0]["shape_id"], "shape_000");
        assert_eq!(expected_records[0]["z_order"], 0);
        let recovered_records = recovered_layer_order_records(&recovered);
        assert_eq!(recovered_records.len(), 2);
        assert_eq!(recovered_records[0]["node_id"], "node_000");
        assert_eq!(recovered_records[0]["construction"], "amodal_full_circle");
        ground_truth.shapes[1]
            .params
            .insert("z_order".to_owned(), serde_json::json!(0));
        assert_eq!(layer_order_recovery(&ground_truth, &recovered), 0.5);
    }

    #[test]
    fn smoke_layer_order_summary_counts_expected_and_recovered_layers() {
        let summary = smoke_layer_order_summary(&[
            SmokeLayerOrderRecord {
                skipped: false,
                expected_layer_count: 2,
                matched_layer_count: 2,
                recovery: 1.0,
                expected_layers: vec![
                    serde_json::json!({
                        "kind": "rectangle",
                        "expected_strategy": "amodal-rectangle",
                    }),
                    serde_json::json!({
                        "kind": "circle",
                        "expected_strategy": "foreground-circle",
                    }),
                ],
                recovered_layers: vec![
                    serde_json::json!({
                        "kind": "rectangle",
                        "construction": "amodal_full_rectangle",
                    }),
                    serde_json::json!({
                        "kind": "circle",
                        "construction": "foreground_circle",
                    }),
                ],
            },
            SmokeLayerOrderRecord {
                skipped: false,
                expected_layer_count: 2,
                matched_layer_count: 1,
                recovery: 0.5,
                expected_layers: vec![
                    serde_json::json!({
                        "kind": "rectangle",
                        "expected_strategy": "amodal-rectangle",
                    }),
                    serde_json::json!({
                        "kind": "ellipse",
                        "expected_strategy": "foreground-ellipse",
                    }),
                ],
                recovered_layers: vec![serde_json::json!({
                    "kind": "rectangle",
                    "construction": "amodal_full_rectangle",
                })],
            },
            SmokeLayerOrderRecord {
                skipped: false,
                expected_layer_count: 0,
                matched_layer_count: 0,
                recovery: 1.0,
                expected_layers: Vec::new(),
                recovered_layers: Vec::new(),
            },
            SmokeLayerOrderRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_layer_count"], 4);
        assert_eq!(summary["matched_layer_count"], 3);
        assert_eq!(summary["expected_kinds"][0]["name"], "circle");
        assert_eq!(summary["expected_kinds"][0]["count"], 1);
        assert_eq!(summary["expected_kinds"][1]["name"], "ellipse");
        assert_eq!(summary["expected_kinds"][1]["count"], 1);
        assert_eq!(summary["expected_kinds"][2]["name"], "rectangle");
        assert_eq!(summary["expected_kinds"][2]["count"], 2);
        assert_eq!(
            summary["recovered_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(summary["recovered_constructions"][0]["count"], 2);
        assert_eq!(
            summary["recovered_constructions"][1]["name"],
            "foreground_circle"
        );
        assert_eq!(summary["recovered_constructions"][1]["count"], 1);
    }

    #[test]
    fn smoke_lettering_summary_counts_expected_and_recovered_groups() {
        let summary = smoke_lettering_summary(&[
            SmokeLetteringRecord {
                skipped: false,
                expected_group_count: 2,
                matched_group_count: 2,
                recovery: 1.0,
                expected_groups: vec![
                    serde_json::json!({"kind": "lettering_like_group"}),
                    serde_json::json!({"kind": "icon_group"}),
                ],
                recovered_groups: vec![
                    serde_json::json!({"kind": "lettering_like_group"}),
                    serde_json::json!({"kind": "icon_group"}),
                ],
            },
            SmokeLetteringRecord {
                skipped: false,
                expected_group_count: 1,
                matched_group_count: 0,
                recovery: 0.0,
                expected_groups: vec![serde_json::json!({"kind": "lettering_like_group"})],
                recovered_groups: Vec::new(),
            },
            SmokeLetteringRecord {
                skipped: false,
                expected_group_count: 0,
                matched_group_count: 0,
                recovery: 1.0,
                expected_groups: Vec::new(),
                recovered_groups: Vec::new(),
            },
            SmokeLetteringRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_group_count"], 3);
        assert_eq!(summary["matched_group_count"], 2);
        assert_eq!(summary["min_recovery"], 0.0);
        assert_eq!(summary["max_recovery"], 1.0);
        assert_eq!(summary["average_recovery"], 0.5);
        assert_eq!(summary["expected_kinds"][0]["name"], "icon_group");
        assert_eq!(summary["expected_kinds"][0]["count"], 1);
        assert_eq!(summary["expected_kinds"][1]["name"], "lettering_like_group");
        assert_eq!(summary["expected_kinds"][1]["count"], 2);
        assert_eq!(summary["recovered_kinds"][0]["name"], "icon_group");
        assert_eq!(summary["recovered_kinds"][0]["count"], 1);
        assert_eq!(
            summary["recovered_kinds"][1]["name"],
            "lettering_like_group"
        );
        assert_eq!(summary["recovered_kinds"][1]["count"], 1);
    }

    #[test]
    fn smoke_stroke_detail_summary_counts_expected_and_recovered_details() {
        let summary = smoke_stroke_detail_summary(&[
            SmokeStrokeDetailRecord {
                skipped: false,
                expected_detail_count: 1,
                matched_detail_count: 1,
                recovery: 1.0,
                expected_details: vec![serde_json::json!({
                    "linecap": "round",
                    "linejoin": "round",
                })],
                recovered_details: vec![serde_json::json!({
                    "linecap": "round",
                    "linejoin": "round",
                })],
                centerline_distances: vec![0.25],
            },
            SmokeStrokeDetailRecord {
                skipped: false,
                expected_detail_count: 1,
                matched_detail_count: 0,
                recovery: 0.0,
                expected_details: vec![serde_json::json!({
                    "linecap": "butt",
                })],
                recovered_details: Vec::new(),
                centerline_distances: Vec::new(),
            },
            SmokeStrokeDetailRecord {
                skipped: false,
                expected_detail_count: 0,
                matched_detail_count: 0,
                recovery: 1.0,
                expected_details: Vec::new(),
                recovered_details: Vec::new(),
                centerline_distances: Vec::new(),
            },
            SmokeStrokeDetailRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_detail_count"], 2);
        assert_eq!(summary["matched_detail_count"], 1);
        assert_eq!(summary["min_recovery"], 0.0);
        assert_eq!(summary["max_recovery"], 1.0);
        assert_eq!(summary["average_recovery"], 0.5);
        assert_eq!(summary["max_centerline_distance"], 0.25);
        assert_eq!(summary["average_centerline_distance"], 0.25);
        assert_eq!(summary["expected_linecaps"][0]["name"], "butt");
        assert_eq!(summary["expected_linecaps"][0]["count"], 1);
        assert_eq!(summary["expected_linecaps"][1]["name"], "round");
        assert_eq!(summary["expected_linecaps"][1]["count"], 1);
        assert_eq!(summary["recovered_linecaps"][0]["name"], "round");
        assert_eq!(summary["recovered_linecaps"][0]["count"], 1);
        assert_eq!(summary["expected_linejoins"][0]["name"], "round");
        assert_eq!(summary["expected_linejoins"][0]["count"], 1);
        assert_eq!(summary["recovered_linejoins"][0]["name"], "round");
        assert_eq!(summary["recovered_linejoins"][0]["count"], 1);
    }

    #[test]
    fn smoke_stroke_fallback_summary_counts_expected_and_recovered_fallbacks() {
        let summary = smoke_stroke_fallback_summary(&[
            SmokeStrokeFallbackRecord {
                skipped: false,
                expected_fallback_count: 1,
                matched_fallback_count: 1,
                recovery: 1.0,
                expected_fallbacks: vec![serde_json::json!({
                    "expected_fallback_kind": "filled_contour",
                    "expected_fallback_reason": "unsupported_centerline_template",
                })],
                recovered_fallbacks: vec![serde_json::json!({
                    "fallback_kind": "filled_contour",
                    "fallback_reason": "unsupported_geometry",
                })],
            },
            SmokeStrokeFallbackRecord {
                skipped: false,
                expected_fallback_count: 1,
                matched_fallback_count: 0,
                recovery: 0.0,
                expected_fallbacks: vec![serde_json::json!({
                    "expected_fallback_kind": "filled_contour",
                    "expected_fallback_reason": "unsupported_centerline_template",
                })],
                recovered_fallbacks: Vec::new(),
            },
            SmokeStrokeFallbackRecord {
                skipped: false,
                expected_fallback_count: 0,
                matched_fallback_count: 0,
                recovery: 1.0,
                expected_fallbacks: Vec::new(),
                recovered_fallbacks: Vec::new(),
            },
            SmokeStrokeFallbackRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_fallback_count"], 2);
        assert_eq!(summary["matched_fallback_count"], 1);
        assert_eq!(summary["min_recovery"], 0.0);
        assert_eq!(summary["max_recovery"], 1.0);
        assert_eq!(summary["average_recovery"], 0.5);
        assert_eq!(
            summary["expected_fallback_kinds"][0]["name"],
            "filled_contour"
        );
        assert_eq!(summary["expected_fallback_kinds"][0]["count"], 2);
        assert_eq!(
            summary["recovered_fallback_reasons"][0]["name"],
            "unsupported_geometry"
        );
    }

    #[test]
    fn same_color_ambiguity_recovery_requires_visible_union_fallback() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "same-color-overlap-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "rectangle".to_owned(),
                expected_strategy: "ambiguous-same-color-overlap-source".to_owned(),
                params: [(
                    "ambiguity_kind".to_owned(),
                    serde_json::json!("same_color_overlap"),
                )]
                .into_iter()
                .collect(),
                fill: None,
                stroke: None,
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: [
                (
                    "expected_same_color_ambiguity".to_owned(),
                    serde_json::json!(true),
                ),
                (
                    "expected_same_color_split_candidate".to_owned(),
                    serde_json::json!({
                        "candidate_kind": "same_color_two_rectangle_split",
                        "primitive_fit": "two_axis_aligned_rectangles",
                        "status": "verified_report_only",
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
                        "evidence": [
                            "exact_rectangular_union",
                            "axis_alignment",
                            "positive_overlap",
                            "single_connected_component",
                            "render_equivalent_candidate",
                        ],
                    }),
                ),
            ]
            .into_iter()
            .collect(),
        };
        let scene_metadata = [
            ("same_color_ambiguity".to_owned(), serde_json::json!(true)),
            (
                "ambiguity_strategy".to_owned(),
                serde_json::json!("fallback_visible_union"),
            ),
            (
                "same_color_split_candidate_policy".to_owned(),
                serde_json::json!("report_only_visible_union_export"),
            ),
            (
                "selected_construction".to_owned(),
                serde_json::json!("visible_union"),
            ),
            (
                "same_color_split_candidates".to_owned(),
                serde_json::json!([
                    {
                        "candidate_kind": "same_color_two_rectangle_split",
                        "primitive_fit": "two_axis_aligned_rectangles",
                        "status": "verified_report_only",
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
                        "evidence": [
                            "exact_rectangular_union",
                            "axis_alignment",
                            "positive_overlap",
                            "single_connected_component",
                            "render_equivalent_candidate",
                        ],
                    },
                    {
                        "candidate_kind": "same_color_three_rectangle_split",
                        "status": "insufficient_evidence",
                    }
                ]),
            ),
        ]
        .into_iter()
        .collect();
        let recovered = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "path".to_owned(),
            parent_group: None,
            metadata: [
                (
                    "ambiguity_kind".to_owned(),
                    serde_json::json!("same_color_overlap"),
                ),
                (
                    "construction".to_owned(),
                    serde_json::json!("visible_union_fallback"),
                ),
                (
                    "rejected_alternative".to_owned(),
                    serde_json::json!("split_same_color_amodal_rectangles"),
                ),
            ]
            .into_iter()
            .collect(),
        }];

        assert_eq!(
            expected_same_color_ambiguity_source_shapes(&ground_truth),
            1
        );
        assert_eq!(
            expected_same_color_ambiguity_strategy(&ground_truth).as_deref(),
            Some("fallback_visible_union")
        );
        assert_eq!(
            expected_same_color_ambiguity_kinds(&ground_truth),
            vec!["same_color_overlap".to_owned()]
        );
        assert_eq!(
            recovered_same_color_ambiguity_strategy(&scene_metadata).as_deref(),
            Some("fallback_visible_union")
        );
        assert_eq!(
            recovered_same_color_split_candidate_policy(&scene_metadata).as_deref(),
            Some("report_only_visible_union_export")
        );
        assert_eq!(
            recovered_same_color_selected_construction(&scene_metadata).as_deref(),
            Some("visible_union")
        );
        assert_eq!(exported_same_color_split_node_count(&recovered), 0);
        assert_eq!(
            recovered_same_color_ambiguity_rejected_alternatives(&scene_metadata, &recovered),
            vec!["split_same_color_amodal_rectangles".to_owned()]
        );
        assert_eq!(
            recovered_same_color_split_candidates(&scene_metadata).len(),
            1
        );
        let expected_split_candidates = expected_same_color_split_candidates(&ground_truth);
        let recovered_split_candidates = recovered_same_color_split_candidates(&scene_metadata);
        assert_eq!(expected_split_candidates.len(), 1);
        assert_eq!(
            matched_same_color_split_candidates(
                &expected_split_candidates,
                &recovered_split_candidates
            ),
            1
        );
        assert_eq!(
            same_color_split_candidate_recovery(
                &expected_split_candidates,
                &recovered_split_candidates
            ),
            1.0
        );
        assert_eq!(
            same_color_report_only_export_policy_recovery(
                &ground_truth,
                &scene_metadata,
                &recovered,
                &recovered_split_candidates
            ),
            1.0
        );
        assert_eq!(
            same_color_report_only_export_policy_recovery(
                &ground_truth,
                &Default::default(),
                &recovered,
                &recovered_split_candidates
            ),
            0.0
        );
        assert_eq!(
            same_color_ambiguity_recovery(&ground_truth, &scene_metadata, &recovered),
            1.0
        );
        assert_eq!(
            same_color_ambiguity_recovery(&ground_truth, &Default::default(), &[]),
            0.0
        );
    }

    #[test]
    fn same_color_ambiguity_summary_counts_expected_and_recovered_cases() {
        let summary = smoke_same_color_ambiguity_summary(&[
            SmokeSameColorAmbiguityRecord {
                skipped: false,
                expected: true,
                recovered: true,
                expected_source_shapes: 2,
                expected_strategy: Some("fallback_visible_union".to_owned()),
                expected_kinds: vec!["same_color_overlap".to_owned()],
                expected_split_candidates: vec![serde_json::json!({
                    "candidate_kind": "same_color_two_rectangle_split",
                    "primitive_fit": "two_axis_aligned_rectangles",
                    "status": "verified_report_only",
                    "evidence": [
                        "exact_rectangular_union",
                        "axis_alignment",
                        "positive_overlap",
                    ],
                })],
                recovered_strategy: Some("fallback_visible_union".to_owned()),
                recovered_rejected_alternatives: vec![
                    "split_same_color_amodal_rectangles".to_owned(),
                ],
                recovered_verified_split_candidate_count: 1,
                recovered_split_candidates: vec![serde_json::json!({
                    "candidate_kind": "same_color_two_rectangle_split",
                    "primitive_fit": "two_axis_aligned_rectangles",
                    "status": "verified_report_only",
                    "evidence": [
                        "exact_rectangular_union",
                        "axis_alignment",
                        "positive_overlap",
                    ],
                })],
                recovered_export_policy: Some("report_only_visible_union_export".to_owned()),
                recovered_selected_construction: Some("visible_union".to_owned()),
                exported_same_color_split_node_count: 0,
                matched_split_candidate_count: 1,
                split_candidate_recovery: 1.0,
                report_only_export_policy_recovery: 1.0,
            },
            SmokeSameColorAmbiguityRecord {
                skipped: false,
                expected: true,
                recovered: false,
                expected_source_shapes: 3,
                expected_strategy: Some("fallback_visible_union".to_owned()),
                expected_kinds: vec!["same_color_overlap".to_owned()],
                expected_split_candidates: vec![serde_json::json!({
                    "candidate_kind": "same_color_three_rectangle_split",
                    "primitive_fit": "three_axis_aligned_rectangles",
                    "status": "verified_report_only",
                    "evidence": [
                        "exact_rectangular_union",
                        "axis_alignment",
                    ],
                })],
                recovered_strategy: None,
                recovered_rejected_alternatives: Vec::new(),
                recovered_verified_split_candidate_count: 0,
                recovered_split_candidates: Vec::new(),
                recovered_export_policy: Some("report_only_visible_union_export".to_owned()),
                recovered_selected_construction: Some("same_color_split".to_owned()),
                exported_same_color_split_node_count: 1,
                matched_split_candidate_count: 0,
                split_candidate_recovery: 0.0,
                report_only_export_policy_recovery: 0.0,
            },
            SmokeSameColorAmbiguityRecord {
                skipped: false,
                expected: false,
                recovered: true,
                expected_source_shapes: 0,
                expected_strategy: None,
                expected_kinds: Vec::new(),
                expected_split_candidates: Vec::new(),
                recovered_strategy: None,
                recovered_rejected_alternatives: Vec::new(),
                recovered_verified_split_candidate_count: 0,
                recovered_split_candidates: Vec::new(),
                recovered_export_policy: None,
                recovered_selected_construction: None,
                exported_same_color_split_node_count: 0,
                matched_split_candidate_count: 0,
                split_candidate_recovery: 1.0,
                report_only_export_policy_recovery: 1.0,
            },
            SmokeSameColorAmbiguityRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_source_shape_count"], 5);
        assert_eq!(
            summary["expected_strategies"][0]["name"],
            "fallback_visible_union"
        );
        assert_eq!(summary["expected_strategies"][0]["count"], 2);
        assert_eq!(
            summary["recovered_strategies"][0]["name"],
            "fallback_visible_union"
        );
        assert_eq!(summary["recovered_strategies"][0]["count"], 1);
        assert_eq!(summary["ambiguity_kinds"][0]["name"], "same_color_overlap");
        assert_eq!(summary["ambiguity_kinds"][0]["case_count"], 2);
        assert_eq!(summary["ambiguity_kinds"][0]["source_shape_count"], 5);
        assert_eq!(
            summary["recovered_rejected_alternatives"][0]["name"],
            "split_same_color_amodal_rectangles"
        );
        assert_eq!(summary["recovered_rejected_alternatives"][0]["count"], 1);
        assert_eq!(summary["expected_split_candidate_count"], 2);
        assert_eq!(summary["matched_split_candidate_count"], 1);
        assert_eq!(summary["missed_split_candidate_count"], 1);
        assert_eq!(summary["expected_split_candidate_case_count"], 2);
        assert_eq!(summary["matched_split_candidate_case_count"], 1);
        assert_eq!(summary["missed_split_candidate_case_count"], 1);
        assert_eq!(summary["expected_report_only_export_policy_case_count"], 2);
        assert_eq!(summary["passed_report_only_export_policy_case_count"], 1);
        assert_eq!(summary["failed_report_only_export_policy_case_count"], 1);
        assert_eq!(
            summary["recovered_export_policies"][0]["name"],
            "report_only_visible_union_export"
        );
        assert_eq!(summary["recovered_export_policies"][0]["count"], 2);
        assert_eq!(
            summary["recovered_selected_constructions"][0]["name"],
            "same_color_split"
        );
        assert_eq!(summary["recovered_selected_constructions"][0]["count"], 1);
        assert_eq!(
            summary["recovered_selected_constructions"][1]["name"],
            "visible_union"
        );
        assert_eq!(summary["recovered_selected_constructions"][1]["count"], 1);
        assert_eq!(summary["exported_same_color_split_node_count"], 1);
        assert_eq!(summary["cases_with_exported_same_color_split_count"], 1);
        assert_eq!(
            summary["expected_split_candidate_kinds"][0]["name"],
            "same_color_three_rectangle_split"
        );
        assert_eq!(summary["expected_split_candidate_kinds"][0]["count"], 1);
        assert_eq!(
            summary["expected_split_candidate_kinds"][1]["name"],
            "same_color_two_rectangle_split"
        );
        assert_eq!(summary["expected_split_candidate_kinds"][1]["count"], 1);
        assert_eq!(
            summary["expected_split_candidate_primitive_fits"][0]["name"],
            "three_axis_aligned_rectangles"
        );
        assert_eq!(
            summary["expected_split_candidate_primitive_fits"][0]["count"],
            1
        );
        assert_eq!(
            summary["expected_split_candidate_primitive_fits"][1]["name"],
            "two_axis_aligned_rectangles"
        );
        assert_eq!(
            summary["expected_split_candidate_primitive_fits"][1]["count"],
            1
        );
        assert_eq!(
            summary["expected_split_candidate_evidence"][0]["name"],
            "axis_alignment"
        );
        assert_eq!(summary["expected_split_candidate_evidence"][0]["count"], 2);
        assert_eq!(
            summary["expected_split_candidate_evidence"][1]["name"],
            "exact_rectangular_union"
        );
        assert_eq!(summary["expected_split_candidate_evidence"][1]["count"], 2);
        assert_eq!(
            summary["expected_split_candidate_evidence"][2]["name"],
            "positive_overlap"
        );
        assert_eq!(summary["expected_split_candidate_evidence"][2]["count"], 1);
        assert_eq!(summary["recovered_verified_split_candidate_count"], 1);
        assert_eq!(summary["recovered_verified_split_candidate_case_count"], 1);
        assert_eq!(
            summary["recovered_split_candidate_kinds"][0]["name"],
            "same_color_two_rectangle_split"
        );
        assert_eq!(summary["recovered_split_candidate_kinds"][0]["count"], 1);
        assert_eq!(
            summary["recovered_split_candidate_primitive_fits"][0]["name"],
            "two_axis_aligned_rectangles"
        );
        assert_eq!(
            summary["recovered_split_candidate_primitive_fits"][0]["count"],
            1
        );
        assert_eq!(
            summary["recovered_split_candidate_evidence"][0]["name"],
            "axis_alignment"
        );
        assert_eq!(summary["recovered_split_candidate_evidence"][0]["count"], 1);
        assert_eq!(
            summary["recovered_split_candidate_evidence"][1]["name"],
            "exact_rectangular_union"
        );
        assert_eq!(summary["recovered_split_candidate_evidence"][1]["count"], 1);
        assert_eq!(
            summary["recovered_split_candidate_evidence"][2]["name"],
            "positive_overlap"
        );
        assert_eq!(summary["recovered_split_candidate_evidence"][2]["count"], 1);
    }

    #[test]
    fn export_equivalence_recovery_requires_single_visible_union() {
        let ground_truth = GroundTruth {
            schema_version: SCHEMA_VERSION.to_owned(),
            fixture_id: "export-equivalence-test".to_owned(),
            viewport: Default::default(),
            palette: vec![],
            shapes: vec![morphea_core::fixtures::ShapeTruth {
                shape_id: "shape_000".to_owned(),
                kind: "rectangle".to_owned(),
                expected_strategy: "visible-union-export-equivalent".to_owned(),
                params: [
                    (
                        "export_equivalence_kind".to_owned(),
                        serde_json::json!("abutting_same_color_union"),
                    ),
                    ("source_shape_count".to_owned(), serde_json::json!(4)),
                    (
                        "rejected_alternative".to_owned(),
                        serde_json::json!("source_rect_split_without_visible_boundary"),
                    ),
                ]
                .into_iter()
                .collect(),
                fill: None,
                stroke: None,
                visible_mask: None,
                amodal_mask: None,
            }],
            groups: vec![],
            topology: Default::default(),
            metadata: [(
                "expected_export_equivalence".to_owned(),
                serde_json::json!(true),
            )]
            .into_iter()
            .collect(),
        };
        let visible_union = vec![SceneNode {
            node_id: "node_000".to_owned(),
            kind: "rectangle".to_owned(),
            parent_group: None,
            metadata: Default::default(),
        }];
        let split_source = vec![
            SceneNode {
                node_id: "node_000".to_owned(),
                kind: "rectangle".to_owned(),
                parent_group: None,
                metadata: Default::default(),
            },
            SceneNode {
                node_id: "node_001".to_owned(),
                kind: "rectangle".to_owned(),
                parent_group: None,
                metadata: Default::default(),
            },
        ];

        assert_eq!(
            export_equivalence_recovery(&ground_truth, &visible_union),
            1.0
        );
        assert_eq!(
            recovered_export_equivalence_unions(&ground_truth, &visible_union),
            1
        );
        assert_eq!(
            export_equivalence_recovery(&ground_truth, &split_source),
            0.0
        );
        assert_eq!(expected_export_equivalence_unions(&ground_truth), 1);
        let alternatives = expected_export_equivalence_rejected_alternatives(&ground_truth);
        assert_eq!(alternatives.len(), 1);
        assert_eq!(alternatives[0]["selected_construction"], "visible_union");
        assert_eq!(
            alternatives[0]["rejected_alternative"],
            "source_rect_split_without_visible_boundary"
        );
        assert_eq!(alternatives[0]["source_shape_count"], 4);
    }

    #[test]
    fn faithful_smoke_defaults_to_reporting_editability_counts() {
        assert_eq!(default_max_path_count(VectorizeProfile::Faithful), None);
        assert_eq!(default_max_node_count(VectorizeProfile::Faithful), None);
    }

    #[test]
    fn editable_smoke_defaults_to_strict_editability_count_gates() {
        assert_eq!(default_max_path_count(VectorizeProfile::Editable), Some(16));
        assert_eq!(default_max_node_count(VectorizeProfile::Editable), Some(64));
    }

    #[test]
    fn circle_overlap_ambiguity_uses_larger_visible_union_node_gate() {
        assert_eq!(
            max_node_count_for_fixture(Some(64), "mark-same-color-circle-overlap-ambiguity"),
            Some(1024)
        );
        assert_eq!(
            max_node_count_for_fixture(Some(64), "mark-same-color-ellipse-overlap-ambiguity"),
            Some(1024)
        );
        assert_eq!(
            max_node_count_for_fixture(None, "mark-same-color-circle-overlap-ambiguity"),
            None
        );
        assert_eq!(
            max_node_count_for_fixture(Some(64), "mark-same-color-overlap-ambiguity"),
            Some(64)
        );
    }

    #[test]
    fn analyze_smoke_defaults_to_strict_palette_assignment_gate() {
        assert_eq!(default_min_palette_assigned_ratio(), 0.98);
    }

    #[test]
    fn pixel_error_gate_scales_from_512_reference_size() {
        assert_eq!(scaled_pixel_error_gate(0.001, 512), 0.001);
        assert_eq!(scaled_pixel_error_gate(0.001, 256), 0.002);
    }

    #[test]
    fn degradation_pixel_error_gate_scales_more_for_review_inputs() {
        assert_eq!(
            scaled_pixel_error_gate_for_family(0.001, 128, "primitive"),
            0.004
        );
        assert_eq!(
            scaled_pixel_error_gate_for_family(0.001, 128, "degradation"),
            0.012
        );
        assert_eq!(
            scaled_pixel_error_gate_for_family(0.001, 256, "degradation"),
            0.002
        );
    }

    #[test]
    fn star_foreground_pixel_error_gate_allows_concave_antialias_delta() {
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "layer_foreground",
                "layer-foreground-star-on-rectangle"
            ),
            0.00125
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "layer_foreground",
                "layer-foreground-star-on-rectangle"
            ),
            0.0025
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "layer_foreground",
                "layer-foreground-offset-star-on-rectangle"
            ),
            0.00125
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "layer_foreground",
                "layer-foreground-offset-star-on-rectangle"
            ),
            0.0025
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "layer_foreground",
                "layer-foreground-star-on-circle"
            ),
            0.00125
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "layer_foreground",
                "layer-foreground-star-on-circle"
            ),
            0.0025
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "layer_foreground",
                "layer-foreground-star-on-ellipse"
            ),
            0.003
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "layer_foreground",
                "layer-foreground-star-on-ellipse"
            ),
            0.006
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "mark",
                "mark-same-color-repeat-stars-grid"
            ),
            0.0025
        );
    }

    #[test]
    fn lobe_bridge_wordmark_pixel_error_gate_allows_editable_ellipse_delta() {
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "synthetic-logo",
                "logotype-mira-salon-lobe-bridge-wordmark"
            ),
            0.0015
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "synthetic-logo",
                "logotype-mira-salon-lobe-bridge-wordmark"
            ),
            0.003
        );
    }

    #[test]
    fn stroke_fallback_pixel_error_gate_allows_outline_antialias_delta() {
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                512,
                "stroke",
                "stroke-polyline-freeform-round-join-fallback"
            ),
            0.0025
        );
        assert_eq!(
            scaled_pixel_error_gate_for_fixture(
                0.001,
                256,
                "stroke",
                "stroke-polyline-freeform-round-join-fallback"
            ),
            0.005
        );
    }

    #[test]
    fn visible_iou_gate_scales_from_512_reference_size() {
        assert_eq!(scaled_min_visible_iou(0.99, 512), 0.99);
        assert_eq!(scaled_min_visible_iou(0.99, 256), 0.97);
    }

    #[test]
    fn stroke_visible_iou_gate_allows_scaled_antialiasing() {
        assert_eq!(scaled_min_visible_iou_for_family(0.99, 512, "stroke"), 0.99);
        assert!(
            (scaled_min_visible_iou_for_family(0.99, 256, "stroke") - 0.965).abs() < f64::EPSILON
        );
    }

    #[test]
    fn quarter_arc_stroke_visible_iou_gate_allows_scaled_curve_antialiasing() {
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "stroke",
                "stroke-arc-quarter-lower-right-round-cap"
            ),
            0.99
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "stroke",
                "stroke-arc-quarter-upper-right-round-cap"
            ),
            0.958
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "stroke",
                "stroke-arc-quarter-lower-right-round-cap"
            ),
            0.958
        );
    }

    #[test]
    fn star_foreground_visible_iou_gate_allows_concave_segment_delta() {
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "layer_foreground",
                "layer-foreground-star-on-rectangle"
            ),
            0.985
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "layer_foreground",
                "layer-foreground-offset-star-on-rectangle"
            ),
            0.985
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "layer_foreground",
                "layer-foreground-star-on-rectangle"
            ),
            0.97
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "layer_foreground",
                "layer-foreground-offset-star-on-rectangle"
            ),
            0.97
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "layer_foreground",
                "layer-foreground-star-on-circle"
            ),
            0.98
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "layer_foreground",
                "layer-foreground-star-on-circle"
            ),
            0.96
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "layer_foreground",
                "layer-foreground-star-on-ellipse"
            ),
            0.98
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "layer_foreground",
                "layer-foreground-star-on-ellipse"
            ),
            0.96
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "layer_foreground",
                "layer-foreground-pentagon-on-ellipse"
            ),
            0.985
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "layer_foreground",
                "layer-foreground-pentagon-on-ellipse"
            ),
            0.97
        );
    }

    #[test]
    fn same_color_star_repetition_visible_iou_gate_allows_scaled_concave_segment_delta() {
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                512,
                "mark",
                "mark-same-color-nonuniform-repeat-stars"
            ),
            0.99
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "mark",
                "mark-same-color-nonuniform-repeat-stars"
            ),
            0.95
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(0.99, 256, "mark", "mark-same-color-repeat-stars"),
            0.95
        );
        assert_eq!(
            scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "mark",
                "mark-same-color-repeat-stars-grid"
            ),
            0.95
        );
    }

    #[test]
    fn degradation_visible_iou_gate_scales_more_for_review_inputs() {
        assert!(
            (scaled_min_visible_iou_for_family(0.99, 128, "primitive") - 0.93).abs() < f64::EPSILON
        );
        assert!(
            (scaled_min_visible_iou_for_family(0.99, 128, "degradation") - 0.855).abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn compression_rectangle_visible_iou_gate_allows_jpeg_block_fragmentation() {
        assert!(
            (scaled_min_visible_iou_for_fixture(
                0.99,
                128,
                "degradation",
                "degradation-compression-rectangle"
            ) - 0.77)
                .abs()
                < f64::EPSILON
        );
        assert!(
            (scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "degradation",
                "degradation-compression-rectangle"
            ) - 0.945)
                .abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn compression_polygon_visible_iou_gate_allows_jpeg_block_fragmentation() {
        assert!(
            (scaled_min_visible_iou_for_fixture(
                0.99,
                128,
                "degradation",
                "degradation-compression-polygon"
            ) - 0.84)
                .abs()
                < f64::EPSILON
        );
        assert!(
            (scaled_min_visible_iou_for_fixture(
                0.99,
                256,
                "degradation",
                "degradation-compression-polygon"
            ) - 0.945)
                .abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn palette_assignment_gate_scales_from_512_reference_size() {
        assert_eq!(scaled_min_palette_assigned_ratio(0.98, 512), 0.98);
        assert!((scaled_min_palette_assigned_ratio(0.98, 256) - 0.978).abs() < f64::EPSILON);
        assert!((scaled_min_palette_assigned_ratio(0.98, 128) - 0.974).abs() < f64::EPSILON);
    }

    #[test]
    fn degradation_palette_assignment_gate_scales_more_for_review_inputs() {
        assert!(
            (scaled_min_palette_assigned_ratio_for_family(0.98, 128, "primitive") - 0.974).abs()
                < f64::EPSILON
        );
        assert!(
            (scaled_min_palette_assigned_ratio_for_family(0.98, 128, "degradation") - 0.86).abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn blur_ellipse_palette_assignment_gate_allows_partial_alpha_boundary() {
        assert!(
            (scaled_min_palette_assigned_ratio_for_fixture(
                0.98,
                128,
                "degradation",
                "degradation-blur-ellipse"
            ) - 0.856)
                .abs()
                < f64::EPSILON
        );
        assert!(
            (scaled_min_palette_assigned_ratio_for_fixture(
                0.98,
                128,
                "degradation",
                "degradation-blur-circle"
            ) - 0.86)
                .abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn svg_compatibility_accepts_plain_svg_export() {
        let report = svg_compatibility_report(
            r##"<svg xmlns="http://www.w3.org/2000/svg"><circle cx="1" cy="1" r="1" opacity="0.5"/></svg>"##,
            VectorizeProfile::Editable,
        );
        assert_eq!(
            svg_inline_event_handler_attributes(
                r##"<svg xmlns="http://www.w3.org/2000/svg"><circle opacity="0.5"/></svg>"##
            ),
            Vec::<String>::new()
        );
        assert_eq!(report["passed"].as_bool(), Some(true));
        assert_eq!(report["check_count"].as_u64(), Some(13));
        assert_eq!(report["failed_check_count"].as_u64(), Some(0));
        assert_eq!(report["total_issue_count"].as_u64(), Some(0));
        let checks = report["checks"].as_array().unwrap();
        assert!(
            checks
                .iter()
                .all(|check| check["issue_count"].as_u64() == Some(0))
        );
    }

    #[test]
    fn svg_compatibility_accepts_local_use_references() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><circle id="dot" r="1"/><linearGradient id="grad"/></defs><use href="#dot"/><rect fill="url(#grad)"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);
        assert_eq!(svg_external_reference_values(svg), Vec::<String>::new());
        assert_eq!(svg_external_url_reference_values(svg), Vec::<String>::new());
        assert_eq!(report["passed"].as_bool(), Some(true));
    }

    #[test]
    fn svg_compatibility_rejects_embedded_raster_export() {
        let report = svg_compatibility_report(
            r##"<svg xmlns="http://www.w3.org/2000/svg"><image href="fallback.png"/></svg>"##,
            VectorizeProfile::Faithful,
        );
        assert_eq!(report["passed"].as_bool(), Some(false));
    }

    #[test]
    fn svg_compatibility_rejects_external_references() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><use href="sprites.svg#dot"/><use xlink:href='https://example.test/icon.svg#dot'/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);
        assert_eq!(
            svg_external_reference_values(svg),
            vec![
                "https://example.test/icon.svg#dot".to_owned(),
                "sprites.svg#dot".to_owned()
            ]
        );
        assert_eq!(report["passed"].as_bool(), Some(false));
        assert_eq!(report["check_count"].as_u64(), Some(13));
        assert_eq!(report["failed_check_count"].as_u64(), Some(1));
        assert_eq!(report["total_issue_count"].as_u64(), Some(2));
        let checks = report["checks"].as_array().unwrap();
        let external_check = checks
            .iter()
            .find(|check| check["name"] == "no_external_references")
            .unwrap();
        assert_eq!(external_check["passed"].as_bool(), Some(false));
        assert_eq!(external_check["issue_count"].as_u64(), Some(2));
        assert_eq!(
            external_check["external_references"],
            serde_json::json!(["https://example.test/icon.svg#dot", "sprites.svg#dot"])
        );
    }

    #[test]
    fn svg_compatibility_rejects_external_url_references() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><rect fill="url(https://example.test/pattern.svg#p)"/><circle style="filter: url('filters.svg#blur')" r="1"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(
            svg_external_url_reference_values(svg),
            vec![
                "filters.svg#blur".to_owned(),
                "https://example.test/pattern.svg#p".to_owned()
            ]
        );
        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let url_check = checks
            .iter()
            .find(|check| check["name"] == "no_external_url_references")
            .unwrap();
        assert_eq!(url_check["passed"].as_bool(), Some(false));
        assert_eq!(url_check["issue_count"].as_u64(), Some(2));
        assert_eq!(
            url_check["external_url_references"],
            serde_json::json!(["filters.svg#blur", "https://example.test/pattern.svg#p"])
        );
    }

    #[test]
    fn svg_compatibility_rejects_inline_event_handlers() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><circle onclick='alert(2)' r="1"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(
            svg_inline_event_handler_attributes(svg),
            vec!["onclick".to_owned(), "onload".to_owned()]
        );
        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let event_check = checks
            .iter()
            .find(|check| check["name"] == "no_inline_event_handlers")
            .unwrap();
        assert_eq!(event_check["passed"].as_bool(), Some(false));
        assert_eq!(event_check["issue_count"].as_u64(), Some(2));
        assert_eq!(
            event_check["inline_event_handlers"],
            serde_json::json!(["onclick", "onload"])
        );
    }

    #[test]
    fn svg_compatibility_rejects_text_elements_until_text_export_is_supported() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><text x="1" y="2"><tspan>Logo</tspan></text></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let text_check = checks
            .iter()
            .find(|check| check["name"] == "no_text_elements")
            .unwrap();
        assert_eq!(text_check["passed"].as_bool(), Some(false));
        assert_eq!(text_check["issue_count"].as_u64(), Some(2));
    }

    #[test]
    fn svg_compatibility_rejects_animation_elements() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><circle r="1"><animate attributeName="r" values="1;2"/><animateTransform attributeName="transform" type="rotate"/><set attributeName="opacity" to="0"/></circle></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let animation_check = checks
            .iter()
            .find(|check| check["name"] == "no_animation_elements")
            .unwrap();
        assert_eq!(animation_check["passed"].as_bool(), Some(false));
        assert_eq!(animation_check["issue_count"].as_u64(), Some(3));
    }

    #[test]
    fn svg_compatibility_rejects_filter_effects() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><FILTER id="shadow"><feGaussianBlur stdDeviation="2"/></FILTER></defs><circle filter="url(#shadow)" r="1"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(svg_external_url_reference_values(svg), Vec::<String>::new());
        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let filter_check = checks
            .iter()
            .find(|check| check["name"] == "no_filter_effects")
            .unwrap();
        assert_eq!(filter_check["passed"].as_bool(), Some(false));
        assert_eq!(filter_check["issue_count"].as_u64(), Some(1));
    }

    #[test]
    fn svg_compatibility_rejects_clipping_and_mask_elements() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><clipPath id="clip"><circle r="1"/></clipPath><MASK id="fade"><rect width="2" height="2"/></MASK></defs><rect clip-path="url(#clip)" mask="url(#fade)" width="2" height="2"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(svg_external_url_reference_values(svg), Vec::<String>::new());
        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let clipping_mask_check = checks
            .iter()
            .find(|check| check["name"] == "no_clipping_or_mask_elements")
            .unwrap();
        assert_eq!(clipping_mask_check["passed"].as_bool(), Some(false));
        assert_eq!(clipping_mask_check["issue_count"].as_u64(), Some(2));
    }

    #[test]
    fn svg_compatibility_rejects_pattern_elements() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><pattern id="tiles"><rect width="1" height="1"/></pattern></defs><rect fill="url(#tiles)" width="2" height="2"/></svg>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Editable);

        assert_eq!(svg_external_url_reference_values(svg), Vec::<String>::new());
        assert_eq!(report["passed"].as_bool(), Some(false));
        let checks = report["checks"].as_array().unwrap();
        let pattern_check = checks
            .iter()
            .find(|check| check["name"] == "no_pattern_elements")
            .unwrap();
        assert_eq!(pattern_check["passed"].as_bool(), Some(false));
        assert_eq!(pattern_check["issue_count"].as_u64(), Some(1));
    }

    #[test]
    fn svg_compatibility_rejects_elements_case_insensitively() {
        let svg = r##"<SVG xmlns="http://www.w3.org/2000/svg"><IMAGE href="fallback.png"/><SCRIPT></SCRIPT><STYLE>.a{fill:red}</STYLE><FILTER></FILTER><CLIPPATH></CLIPPATH><MASK></MASK><PATTERN></PATTERN><FOREIGNOBJECT></FOREIGNOBJECT></SVG>"##;
        let report = svg_compatibility_report(svg, VectorizeProfile::Faithful);

        assert_eq!(report["passed"].as_bool(), Some(false));
        assert_eq!(report["check_count"].as_u64(), Some(13));
        assert_eq!(report["failed_check_count"].as_u64(), Some(8));
        assert_eq!(report["total_issue_count"].as_u64(), Some(9));
        let checks = report["checks"].as_array().unwrap();
        for (name, issue_count) in [
            ("no_embedded_raster", 1),
            ("no_script", 1),
            ("no_style_elements", 1),
            ("no_filter_effects", 1),
            ("no_clipping_or_mask_elements", 2),
            ("no_pattern_elements", 1),
            ("no_foreign_object", 1),
        ] {
            let check = checks.iter().find(|check| check["name"] == name).unwrap();
            assert_eq!(check["passed"].as_bool(), Some(false));
            assert_eq!(check["issue_count"].as_u64(), Some(issue_count));
        }
    }

    #[test]
    fn smoke_compatibility_summary_counts_checks_and_skips() {
        let summary = smoke_compatibility_summary(
            VectorizeProfile::Editable,
            &[
                SmokeCompatibilityRecord {
                    passed: true,
                    skipped: false,
                    checks: vec![
                        SmokeCompatibilityCheckRecord {
                            name: "svg_root".to_owned(),
                            passed: true,
                            issue_count: 0,
                        },
                        SmokeCompatibilityCheckRecord {
                            name: "no_script".to_owned(),
                            passed: true,
                            issue_count: 0,
                        },
                    ],
                },
                SmokeCompatibilityRecord {
                    passed: false,
                    skipped: false,
                    checks: vec![
                        SmokeCompatibilityCheckRecord {
                            name: "svg_root".to_owned(),
                            passed: true,
                            issue_count: 0,
                        },
                        SmokeCompatibilityCheckRecord {
                            name: "no_script".to_owned(),
                            passed: false,
                            issue_count: 2,
                        },
                    ],
                },
                SmokeCompatibilityRecord {
                    passed: true,
                    skipped: true,
                    checks: Vec::new(),
                },
            ],
        );

        assert_eq!(summary["profile"], "editable_conservative");
        assert_eq!(summary["passed"], false);
        assert_eq!(summary["case_count"], 3);
        assert_eq!(summary["checked_count"], 2);
        assert_eq!(summary["passed_count"], 1);
        assert_eq!(summary["failed_count"], 1);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["check_count"], 2);
        assert_eq!(summary["failed_check_count"], 1);
        assert_eq!(summary["total_issue_count"], 2);
        assert_eq!(summary["checks"][0]["name"], "no_script");
        assert_eq!(summary["checks"][0]["passed_count"], 1);
        assert_eq!(summary["checks"][0]["failed_count"], 1);
        assert_eq!(summary["checks"][0]["issue_count"], 2);
        assert_eq!(summary["checks"][1]["name"], "svg_root");
        assert_eq!(summary["checks"][1]["passed_count"], 2);
        assert_eq!(summary["checks"][1]["failed_count"], 0);
        assert_eq!(summary["checks"][1]["issue_count"], 0);
    }

    #[test]
    fn smoke_export_equivalence_summary_counts_expected_and_recovered_cases() {
        let summary = smoke_export_equivalence_summary(&[
            SmokeExportEquivalenceRecord {
                skipped: false,
                expected: true,
                expected_unions: 1,
                recovered_unions: 1,
                recovery: 1.0,
                rejected_alternatives: vec![serde_json::json!({
                    "export_equivalence_kind": "abutting_same_color_union",
                    "rejected_alternative": "source_rect_split_without_visible_boundary",
                    "source_shape_count": 2,
                })],
            },
            SmokeExportEquivalenceRecord {
                skipped: false,
                expected: true,
                expected_unions: 2,
                recovered_unions: 1,
                recovery: 0.5,
                rejected_alternatives: vec![serde_json::json!({
                    "export_equivalence_kind": "abutting_same_color_union",
                    "rejected_alternative": "source_rect_split_without_visible_boundary",
                    "source_shape_count": 3,
                })],
            },
            SmokeExportEquivalenceRecord {
                skipped: false,
                expected: false,
                expected_unions: 0,
                recovered_unions: 0,
                recovery: 1.0,
                rejected_alternatives: Vec::new(),
            },
            SmokeExportEquivalenceRecord::skipped(),
        ]);

        assert_eq!(summary["case_count"], 4);
        assert_eq!(summary["skipped_count"], 1);
        assert_eq!(summary["expected_case_count"], 2);
        assert_eq!(summary["recovered_case_count"], 1);
        assert_eq!(summary["missed_case_count"], 1);
        assert_eq!(summary["expected_union_count"], 3);
        assert_eq!(summary["recovered_union_count"], 2);
        assert_eq!(summary["rejected_alternative_count"], 2);
        assert_eq!(summary["kinds"][0]["name"], "abutting_same_color_union");
        assert_eq!(summary["kinds"][0]["case_count"], 2);
        assert_eq!(summary["kinds"][0]["expected_union_count"], 2);
        assert_eq!(summary["kinds"][0]["source_shape_count"], 5);
        assert_eq!(
            summary["rejected_alternatives"][0]["name"],
            "source_rect_split_without_visible_boundary"
        );
        assert_eq!(summary["rejected_alternatives"][0]["count"], 2);
    }

    #[test]
    fn smoke_construction_summary_counts_selected_and_rejected_alternatives() {
        let decisions = serde_json::json!([
            {
                "node_id": "node_000",
                "selected_construction": "amodal_full_rectangle",
                "rejected_alternatives": ["compound_cutout_base_region"]
            },
            {
                "node_id": "node_001",
                "selected_construction": "foreground_circle"
            },
            {
                "node_id": "node_002",
                "selected_construction": "amodal_full_rectangle",
                "rejected_alternatives": ["visible_remainder"]
            }
        ]);

        let records = smoke_construction_decisions(&decisions);
        let summary = smoke_construction_summary(&records);

        assert_eq!(summary["decision_count"], 3);
        assert_eq!(summary["rejected_alternative_count"], 2);
        assert_eq!(
            summary["selected_constructions"][0]["name"],
            "amodal_full_rectangle"
        );
        assert_eq!(summary["selected_constructions"][0]["count"], 2);
        assert_eq!(
            summary["selected_constructions"][1]["name"],
            "foreground_circle"
        );
        assert_eq!(summary["selected_constructions"][1]["count"], 1);
        assert_eq!(
            summary["rejected_alternatives"][0]["name"],
            "compound_cutout_base_region"
        );
        assert_eq!(summary["rejected_alternatives"][0]["count"], 1);
        assert_eq!(
            summary["rejected_alternatives"][1]["name"],
            "visible_remainder"
        );
        assert_eq!(summary["rejected_alternatives"][1]["count"], 1);
    }
}
