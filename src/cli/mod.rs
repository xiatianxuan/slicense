mod detect;
mod generate;
mod check;
mod report;
mod fix_cmd;
mod tree_cmd;
mod scan_cmd;
mod sbom_cmd;
mod audit_cmd;
mod web_cmd;
mod config_cmd;
mod tui_cmd;
mod watch_cmd;
mod hooks_cmd;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "slicense")]
#[command(version = "0.1.0")]
#[command(about = "A CLI tool for managing project licenses", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Detect licenses used in the project
    Detect {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output format
        #[arg(short, long)]
        format: Option<String>,
        /// CI mode
        #[arg(long)]
        ci: bool,
    },
    /// Generate a license file
    Generate {
        /// License type to generate
        #[arg(short, long)]
        license: String,
        /// Author name
        #[arg(short, long)]
        author: String,
        /// Year
        #[arg(short, long)]
        year: Option<String>,
        /// Project name
        #[arg(short, long)]
        project: Option<String>,
        /// Output path
        #[arg(short, long, default_value = "LICENSE")]
        output: PathBuf,
        /// Custom template file
        #[arg(long)]
        template: Option<PathBuf>,
    },
    /// Check license compatibility
    Check {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Strict mode
        #[arg(long)]
        strict: bool,
        /// CI mode
        #[arg(long)]
        ci: bool,
    },
    /// Generate a license report
    Report {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output format (markdown, json, csv, html)
        #[arg(short, long, default_value = "markdown")]
        format: String,
        /// Output file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Auto-fix license issues
    Fix {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// License type to use
        #[arg(short, long)]
        license: Option<String>,
        /// Author name
        #[arg(short, long)]
        author: Option<String>,
    },
    /// Show dependency tree with licenses
    Tree {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Scan multiple projects
    Scan {
        /// Root path to scan
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Max depth
        #[arg(short, long, default_value = "3")]
        depth: usize,
    },
    /// Generate SBOM (Software Bill of Materials)
    Sbom {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Format (spdx, cyclonedx)
        #[arg(short, long, default_value = "spdx")]
        format: String,
        /// Output file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Audit license changes
    Audit {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Save current snapshot
        #[arg(long)]
        save: bool,
        /// Compare with snapshot file
        #[arg(long)]
        compare: Option<PathBuf>,
        /// Snapshot output file
        #[arg(long, default_value = ".slicense-snapshot.json")]
        snapshot: PathBuf,
    },
    /// Start Web UI
    Web {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Port
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
    /// Manage configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Interactive TUI terminal interface
    Tui {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Watch for file changes and re-check licenses
    Watch {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Manage git hooks
    Hooks {
        #[command(subcommand)]
        action: HooksAction,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Initialize configuration file
    Init {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Show current configuration
    Show {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Set configuration value
    Set {
        /// Configuration key
        key: String,
        /// Configuration value
        value: String,
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
pub enum HooksAction {
    /// Install slicense git hook
    Install {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Uninstall slicense git hook
    Uninstall {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Run the hook check manually
    Run {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Commands::Detect { path, format, ci } => detect::run(path, format, ci).await,
        Commands::Generate { license, author, year, project, output, template } => {
            generate::run(license, author, year, project, output, template).await
        }
        Commands::Check { path, strict, ci } => check::run(path, strict, ci).await,
        Commands::Report { path, format, output } => report::run(path, format, output).await,
        Commands::Fix { path, license, author } => fix_cmd::run(path, license, author).await,
        Commands::Tree { path } => tree_cmd::run(path).await,
        Commands::Scan { path, depth } => scan_cmd::run(path, depth).await,
        Commands::Sbom { path, format, output } => sbom_cmd::run(path, format, output).await,
        Commands::Audit { path, save, compare, snapshot } => audit_cmd::run(path, save, compare, snapshot).await,
        Commands::Web { path, port } => web_cmd::run(path, port).await,
        Commands::Config { action } => config_cmd::run(action).await,
        Commands::Tui { path } => tui_cmd::run(path).await,
        Commands::Watch { path } => watch_cmd::run(path).await,
        Commands::Hooks { action } => hooks_cmd::run(action).await,
    }
}