use anyhow::{Context as _, Result, ensure};
use clap::{Parser, Subcommand};
use std::{path::Path, process::Command};

/// The task runner.
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run workspace formatting, compilation, lints, and tests.
    Ci,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Commands::Ci => run_ci(),
    }
}

/// Runs the workspace checks used by continuous integration.
fn run_ci() -> Result<()> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("xtask must be inside the workspace directory")?;

    let checks: &[&[&str]] = &[
        &["fmt", "--all", "--check"],
        &["check", "--workspace", "--all-targets"],
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        &["test", "--workspace", "--all-targets"],
    ];

    for args in checks {
        let label = format!("cargo {}", args.join(" "));
        eprintln!("Running {label}");

        let status = Command::new(env!("CARGO"))
            .args(*args)
            .current_dir(workspace)
            .status()
            .with_context(|| format!("failed to start {label}"))?;

        ensure!(status.success(), "{label} failed: {status}");
    }

    Ok(())
}

#[test]
fn verify_cli() {
    use clap::CommandFactory as _;
    Cli::command().debug_assert();
}
