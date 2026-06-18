use anyhow::Context;
use clap::{Args, Parser, Subcommand, ValueEnum};
use morphea_core::{
    SCHEMA_VERSION,
    eval::{EvaluationOptions, EvaluationReport, TopologyMetrics, compare_svg_to_raster},
    fixtures::{
        FixtureBundle, GroundTruth, GroupTruth, discover_fixture_directories,
        generate_minimal_golden_set, read_json,
    },
    raster::{
        LayerMaskBundle, LayerMaskOptions, analyze_raster_to_layer_mask_bundle,
        attach_visible_iou_from_ground_truth, write_layer_mask_bundle,
    },
    region_graph::{RegionGraphOptions, build_region_graph_from_image},
    schema::{AiProposalBundle, ArtifactKind, ArtifactRef, SceneGroup, SceneNode},
    vectorize::{vectorize_visible_alpha_baseline, vectorize_visible_alpha_editable},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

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
    /// Work with optional AI proposal artifacts.
    Ai(AiCommand),
    /// Print machine-readable version information.
    Version,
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
struct AiCommand {
    #[command(subcommand)]
    command: AiSubcommand,
}

#[derive(Debug, Subcommand)]
enum AiSubcommand {
    /// Validate an AI proposal bundle JSON artifact.
    ValidateProposals(ValidateAiProposalsArgs),
}

#[derive(Debug, Args)]
struct ValidateAiProposalsArgs {
    /// Path to an AiProposalBundle JSON artifact.
    bundle: PathBuf,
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
    /// Minimum expected centerline stroke recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_stroke_recovery: Option<f64>,
    /// Minimum expected cutout/hole recovery ratio. Defaults to 1.0 for editable smoke and 0.0 for faithful smoke.
    #[arg(long)]
    min_cutout_recovery: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum VectorizeProfile {
    Faithful,
    Editable,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Fixtures(command) => match command.command {
            FixturesSubcommand::Generate(args) => generate_fixtures(args),
        },
        Command::Eval(command) => eval_command(command),
        Command::Analyze(command) => analyze_command(command),
        Command::Vectorize(command) => vectorize_command(command),
        Command::Ai(command) => ai_command(command),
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

fn ai_command(command: AiCommand) -> anyhow::Result<()> {
    match command.command {
        AiSubcommand::ValidateProposals(args) => validate_ai_proposals(args),
    }
}

fn validate_ai_proposals(args: ValidateAiProposalsArgs) -> anyhow::Result<()> {
    let bundle: AiProposalBundle = read_json(&args.bundle)
        .with_context(|| format!("failed to read {}", args.bundle.display()))?;
    bundle
        .validate()
        .with_context(|| format!("invalid AI proposal bundle {}", args.bundle.display()))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "passed": true,
            "bundle": args.bundle,
            "input_id": bundle.input_id,
            "provider": bundle.provider,
            "proposal_count": bundle.proposals.len(),
            "artifact_count": bundle.artifacts.len(),
        }))?
    );
    Ok(())
}

fn generate_fixtures(_args: GenerateFixturesArgs) -> anyhow::Result<()> {
    let summary = generate_minimal_golden_set(&_args.output, _args.force)
        .with_context(|| format!("failed to generate fixtures in {}", _args.output.display()))?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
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
    for fixture in fixtures {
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
            failed.push(fixture.fixture_id);
        }
    }

    if failed.is_empty() {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "passed": true,
                "output": args.output,
            }))?
        );
        Ok(())
    } else {
        anyhow::bail!(
            "smoke evaluation failed for fixtures: {}",
            failed.join(", ")
        )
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
        args.ground_truth.as_ref(),
        args.ground_truth_root.as_ref(),
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "bundle": bundle_path,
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
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;

    let mut failed = Vec::new();
    let mut results = Vec::new();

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
            let (bundle_path, analyzed) = analyze_to_output(
                &input_path,
                &output_dir,
                args.max_palette_entries,
                Some(&ground_truth_path),
                Some(&fixture.path),
            )?;
            let best_iou = max_visible_iou(&analyzed);
            let min_visible_iou =
                scaled_min_visible_iou(args.min_visible_iou, input.width.max(input.height));
            let visible_iou_passed = best_iou
                .map(|value| value >= min_visible_iou)
                .unwrap_or(true);
            let palette_assigned_ratio = analyzed.image.palette_assignment.assigned_visible_ratio;
            let palette_assignment_passed =
                palette_assigned_ratio >= args.min_palette_assigned_ratio;
            let passed = visible_iou_passed && palette_assignment_passed;
            if !passed {
                failed.push(format!("{}:{}", fixture.fixture_id, input.path));
            }
            results.push(serde_json::json!({
                "fixture_id": fixture.fixture_id,
                "input": input.path,
                "bundle": bundle_path,
                "segments": analyzed.segments.len(),
                "visible_pixels": analyzed.image.visible_pixels,
                "partial_alpha_ratio": analyzed.image.antialias.partial_alpha_ratio,
                "artifact_risk_ratio": analyzed.image.antialias.artifact_risk_ratio,
                "palette_assigned_visible_ratio": palette_assigned_ratio,
                "min_palette_assigned_ratio": args.min_palette_assigned_ratio,
                "palette_assignment_passed": palette_assignment_passed,
                "palette_unassigned_visible_pixels": analyzed.image.palette_assignment.unassigned_visible_pixels,
                "correction_operations": analyzed.correction_operations.len(),
                "max_visible_iou": best_iou,
                "min_visible_iou": min_visible_iou,
                "visible_iou_passed": visible_iou_passed,
                "passed": passed,
            }));
        }
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "passed": failed.is_empty(),
            "output": args.output,
            "min_visible_iou": args.min_visible_iou,
            "min_palette_assigned_ratio": args.min_palette_assigned_ratio,
            "fixtures": results,
        }))?
    );

    if failed.is_empty() {
        Ok(())
    } else {
        anyhow::bail!("analyze smoke failed for fixtures: {}", failed.join(", "))
    }
}

fn analyze_to_output(
    input: &PathBuf,
    output: &PathBuf,
    max_palette_entries: usize,
    ground_truth: Option<&PathBuf>,
    ground_truth_root: Option<&PathBuf>,
) -> anyhow::Result<(PathBuf, LayerMaskBundle)> {
    fs::create_dir_all(output).with_context(|| format!("failed to create {}", output.display()))?;
    let mut bundle = analyze_raster_to_layer_mask_bundle(
        input.display().to_string(),
        input,
        Some(output),
        LayerMaskOptions {
            max_palette_entries,
            ..LayerMaskOptions::default()
        },
    )
    .with_context(|| format!("failed to analyze {}", input.display()))?;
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

fn vectorize_command(command: VectorizeCommand) -> anyhow::Result<()> {
    match command.command {
        Some(VectorizeSubcommand::Smoke(args)) => vectorize_smoke(args),
        None => vectorize_input(command.input_args),
    }
}

fn vectorize_input(args: VectorizeInputArgs) -> anyhow::Result<()> {
    let input = args
        .input
        .as_ref()
        .context("input path is required unless a vectorize subcommand is used")?;
    let result = vectorize_to_output(input, &args.output, args.artifacts.as_ref(), args.profile)?;
    println!("{}", serde_json::to_string_pretty(&result.summary)?);
    Ok(())
}

fn vectorize_smoke(args: VectorizeSmokeArgs) -> anyhow::Result<()> {
    let fixtures = discover_fixture_directories(&args.fixtures)
        .with_context(|| format!("failed to discover fixtures in {}", args.fixtures.display()))?;
    fs::create_dir_all(&args.output)
        .with_context(|| format!("failed to create {}", args.output.display()))?;
    let min_primitive_recovery = args
        .min_primitive_recovery
        .unwrap_or_else(|| default_min_primitive_recovery(args.profile));
    let min_group_recovery = args
        .min_group_recovery
        .unwrap_or_else(|| default_min_group_recovery(args.profile));
    let min_stroke_recovery = args
        .min_stroke_recovery
        .unwrap_or_else(|| default_min_stroke_recovery(args.profile));
    let min_cutout_recovery = args
        .min_cutout_recovery
        .unwrap_or_else(|| default_min_cutout_recovery(args.profile));
    let max_path_count = args
        .max_path_count
        .or_else(|| default_max_path_count(args.profile));
    let max_node_count = args
        .max_node_count
        .or_else(|| default_max_node_count(args.profile));

    let mut failed = Vec::new();
    let mut results = Vec::new();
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
            let fixture_output = args.output.join(&fixture.fixture_id).join(input_stem);
            fs::create_dir_all(&fixture_output)
                .with_context(|| format!("failed to create {}", fixture_output.display()))?;
            let svg_path = fixture_output.join("output.svg");
            let artifacts = args.artifacts.then(|| fixture_output.join("artifacts"));
            let result =
                vectorize_to_output(&input_path, &svg_path, artifacts.as_ref(), args.profile)?;
            let pixel_error = result.pixel_error;
            let max_pixel_error =
                scaled_pixel_error_gate(args.max_pixel_error, input.width.max(input.height));
            let primitive_recovery = primitive_recovery(
                &bundle.expected_metrics.expected_primitives,
                &result.primitive_kinds,
            );
            let group_recovery = group_recovery(&bundle.ground_truth.groups, &result.scene_groups);
            let stroke_recovery = stroke_recovery(&bundle.ground_truth, &result.primitive_kinds);
            let cutout_recovery = cutout_recovery(&bundle.ground_truth, &result.scene_nodes);
            let topology_passed = topology_matches(&bundle.ground_truth, &result.topology_metrics);
            let path_count_passed = max_path_count
                .map(|max_path_count| result.path_count <= max_path_count)
                .unwrap_or(true);
            let node_count_passed = max_node_count
                .map(|max_node_count| result.node_count <= max_node_count)
                .unwrap_or(true);
            let passed = pixel_error
                .map(|value| value <= max_pixel_error)
                .unwrap_or(false)
                && path_count_passed
                && node_count_passed
                && primitive_recovery >= min_primitive_recovery
                && group_recovery >= min_group_recovery
                && stroke_recovery >= min_stroke_recovery
                && cutout_recovery >= min_cutout_recovery
                && topology_passed;
            if !passed {
                failed.push(format!("{}:{}", fixture.fixture_id, input.path));
            }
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
            summary["stroke_metrics"] = serde_json::json!({
                "expected_centerline_strokes": expected_centerline_strokes(&bundle.ground_truth),
                "recovered_strokes": recovered_stroke_count(&result.primitive_kinds),
                "stroke_recovery": stroke_recovery,
            });
            summary["cutout_metrics"] = serde_json::json!({
                "expected_cutouts": expected_cutouts(&bundle.ground_truth),
                "recovered_cutouts": recovered_cutout_count(&result.scene_nodes),
                "cutout_recovery": cutout_recovery,
            });
            summary["editability_gates"] = serde_json::json!({
                "max_path_count": max_path_count,
                "path_count_passed": path_count_passed,
                "max_node_count": max_node_count,
                "node_count_passed": node_count_passed,
            });
            let report_path = fixture_output.join("report.json");
            fs::write(&report_path, serde_json::to_string_pretty(&summary)?)
                .with_context(|| format!("failed to write {}", report_path.display()))?;
            results.push(serde_json::json!({
                "fixture_id": fixture.fixture_id,
                "input": input.path,
                "report": report_path,
                "output": svg_path,
                "pixel_error": pixel_error,
                "max_pixel_error": max_pixel_error,
                "primitive_recovery": primitive_recovery,
                "group_recovery": group_recovery,
                "stroke_recovery": stroke_recovery,
                "cutout_recovery": cutout_recovery,
                "topology_passed": topology_passed,
                "path_count": result.path_count,
                "max_path_count": max_path_count,
                "path_count_passed": path_count_passed,
                "node_count": result.node_count,
                "max_node_count": max_node_count,
                "node_count_passed": node_count_passed,
                "passed": passed,
            }));
        }
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "passed": failed.is_empty(),
            "output": args.output,
            "profile": vectorize_profile_name(args.profile),
            "max_pixel_error": args.max_pixel_error,
            "max_path_count": max_path_count,
            "max_node_count": max_node_count,
            "min_primitive_recovery": min_primitive_recovery,
            "min_group_recovery": min_group_recovery,
            "min_stroke_recovery": min_stroke_recovery,
            "min_cutout_recovery": min_cutout_recovery,
            "fixtures": results,
        }))?
    );

    if failed.is_empty() {
        Ok(())
    } else {
        anyhow::bail!("vectorize smoke failed for fixtures: {}", failed.join(", "))
    }
}

struct VectorizeOutput {
    summary: serde_json::Value,
    pixel_error: Option<f64>,
    path_count: u32,
    node_count: u32,
    primitive_kinds: Vec<String>,
    scene_nodes: Vec<SceneNode>,
    scene_groups: Vec<SceneGroup>,
    topology_metrics: TopologyMetrics,
}

fn vectorize_to_output(
    input: &PathBuf,
    output: &PathBuf,
    artifacts: Option<&PathBuf>,
    profile: VectorizeProfile,
) -> anyhow::Result<VectorizeOutput> {
    let vectorization = match profile {
        VectorizeProfile::Faithful => vectorize_visible_alpha_baseline(input),
        VectorizeProfile::Editable => vectorize_visible_alpha_editable(input),
    }
    .with_context(|| format!("failed to vectorize {}", input.display()))?;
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
    let comparison =
        compare_svg_to_raster(&vectorization.svg, input, artifacts.map(PathBuf::as_path))
            .with_context(|| "failed to compare vectorized output against input raster")?;
    let mut artifacts = comparison.artifacts;
    artifacts.push(ArtifactRef {
        kind: ArtifactKind::SceneGraph,
        path: scene_graph_path.display().to_string(),
        width: None,
        height: None,
        sha256: None,
    });
    let topology_metrics = comparison.topology_metrics.clone();
    let summary = serde_json::json!({
            "output": output,
            "scene_graph": scene_graph_path,
            "profile": vectorize_profile_name(profile),
            "render_metrics": comparison.metrics,
            "topology_metrics": topology_metrics,
            "editability_metrics": {
                "path_count": vectorization.path_count,
                "node_count": vectorization.node_count,
            },
            "artifacts": artifacts,
    });
    let scene_nodes = vectorization.scene_graph.nodes;
    let scene_groups = vectorization.scene_graph.groups;
    let primitive_kinds = scene_nodes.iter().map(|node| node.kind.clone()).collect();

    Ok(VectorizeOutput {
        summary,
        pixel_error: comparison.metrics.pixel_error,
        path_count: vectorization.path_count,
        node_count: vectorization.node_count,
        primitive_kinds,
        scene_nodes,
        scene_groups,
        topology_metrics,
    })
}

fn primitive_recovery(expected: &[String], recovered: &[String]) -> f64 {
    if expected.is_empty() {
        return 1.0;
    }

    let mut recovered_counts = std::collections::BTreeMap::<&str, usize>::new();
    for primitive in recovered {
        *recovered_counts
            .entry(canonical_primitive_kind(primitive))
            .or_default() += 1;
    }

    let mut matched = 0_usize;
    for primitive in expected {
        if let Some(count) = recovered_counts.get_mut(canonical_primitive_kind(primitive)) {
            if *count > 0 {
                *count -= 1;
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

fn expected_centerline_strokes(ground_truth: &GroundTruth) -> usize {
    ground_truth
        .shapes
        .iter()
        .filter(|shape| shape.kind == "centerline_stroke")
        .count()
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

fn default_min_stroke_recovery(profile: VectorizeProfile) -> f64 {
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

fn default_min_palette_assigned_ratio() -> f64 {
    0.98
}

fn scaled_pixel_error_gate(base_max_pixel_error: f64, longest_side: u32) -> f64 {
    if longest_side == 0 {
        return base_max_pixel_error;
    }

    base_max_pixel_error * (512.0 / f64::from(longest_side))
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
    use morphea_core::schema::{AiProposal, AiProposalProvider, AiProposalSource, AiProposalType};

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
    fn group_recovery_matches_kind_and_child_count() {
        let expected = vec![GroupTruth {
            group_id: "expected".to_owned(),
            children: vec![
                "shape_000".to_owned(),
                "shape_001".to_owned(),
                "shape_002".to_owned(),
            ],
            kind: "same_color_repetition".to_owned(),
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
    fn faithful_smoke_defaults_to_reporting_stroke_recovery() {
        assert_eq!(default_min_stroke_recovery(VectorizeProfile::Faithful), 0.0);
    }

    #[test]
    fn editable_smoke_defaults_to_full_stroke_recovery_gate() {
        assert_eq!(default_min_stroke_recovery(VectorizeProfile::Editable), 1.0);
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
    fn analyze_smoke_defaults_to_strict_palette_assignment_gate() {
        assert_eq!(default_min_palette_assigned_ratio(), 0.98);
    }

    #[test]
    fn pixel_error_gate_scales_from_512_reference_size() {
        assert_eq!(scaled_pixel_error_gate(0.001, 512), 0.001);
        assert_eq!(scaled_pixel_error_gate(0.001, 256), 0.002);
    }

    #[test]
    fn visible_iou_gate_scales_from_512_reference_size() {
        assert_eq!(scaled_min_visible_iou(0.99, 512), 0.99);
        assert_eq!(scaled_min_visible_iou(0.99, 256), 0.97);
    }
}
