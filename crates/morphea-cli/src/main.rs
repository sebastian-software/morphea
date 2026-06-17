use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use morphea_core::{
    SCHEMA_VERSION,
    eval::{EvaluationOptions, EvaluationReport},
    fixtures::generate_minimal_golden_set,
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
    /// Evaluate a fixture or output artifact.
    Eval(EvalArgs),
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
struct EvalArgs {
    /// Fixture directory containing manifest.json.
    fixture: PathBuf,
    /// Optional report output path. Defaults to stdout.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Optional directory for rendered comparison artifacts.
    #[arg(long)]
    artifacts: Option<PathBuf>,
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
        Command::Eval(args) => eval_fixture(args),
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

fn eval_fixture(args: EvalArgs) -> anyhow::Result<()> {
    let report = EvaluationReport::evaluate_fixture(
        &args.fixture,
        EvaluationOptions {
            artifacts_dir: args.artifacts,
        },
    )
    .with_context(|| format!("failed to evaluate fixture {}", args.fixture.display()))?;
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

fn not_implemented(command: &str, input: PathBuf) -> anyhow::Result<()> {
    anyhow::bail!(
        "`morphea {command}` is reserved for a later milestone; input was {}",
        input.display()
    )
}
