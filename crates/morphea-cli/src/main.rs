use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use morphea_core::{
    SCHEMA_VERSION,
    eval::{EvaluationOptions, EvaluationReport},
    fixtures::{discover_fixture_directories, generate_minimal_golden_set},
};
use std::{fs, path::PathBuf};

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
    Analyze(AnalyzeArgs),
    /// Vectorize a raster input.
    Vectorize(VectorizeArgs),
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
}

#[derive(Debug, Args)]
struct AnalyzeArgs {
    /// Input raster or fixture path.
    input: PathBuf,
}

#[derive(Debug, Args)]
struct VectorizeArgs {
    /// Input raster path.
    input: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Fixtures(command) => match command.command {
            FixturesSubcommand::Generate(args) => generate_fixtures(args),
        },
        Command::Eval(command) => eval_command(command),
        Command::Analyze(args) => not_implemented("analyze", args.input),
        Command::Vectorize(args) => not_implemented("vectorize", args.input),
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
        let report =
            EvaluationReport::evaluate_fixture(&fixture.path, EvaluationOptions { artifacts_dir })
                .with_context(|| {
                    format!("failed to evaluate fixture {}", fixture.path.display())
                })?;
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

fn not_implemented(command: &str, input: PathBuf) -> anyhow::Result<()> {
    anyhow::bail!(
        "`morphea {command}` is reserved for a later milestone; input was {}",
        input.display()
    )
}
