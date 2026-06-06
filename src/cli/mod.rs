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
mod risk_cmd;
mod notice_cmd;
mod init_cmd;
mod ci_cmd;
mod headers_cmd;
mod summary_cmd;
mod deps_cmd;
mod compat_cmd;
mod plugins_cmd;
mod outdated_cmd;
mod diff_cmd;
mod badge_cmd;
mod version_cmd;
mod why_cmd;
mod lock_cmd;
mod stats_cmd;
mod info_cmd;
mod cache_cmd;
mod policy_cmd;
mod serve_cmd;
mod migrate_cmd;
mod graph_cmd;
mod template_cmd;
mod download_cmd;
mod inspect_cmd;
mod sync_cmd;
mod bench_cmd;
mod waive_cmd;
mod merge_cmd;
mod annotate_cmd;
mod registry_cmd;
mod verify_cmd;
mod unlicense_cmd;
mod compliance_cmd;
mod completion_cmd;
mod validate_cmd;
mod export_cmd;
mod guardian_cmd;
mod translate_cmd;
mod provenance_cmd;
mod renew_cmd;
mod review_cmd;
mod suggest_cmd;
mod explain_cmd;
mod lookup_cmd;
mod classify_cmd;
mod todo_cmd;
mod convert_cmd;
mod digest_cmd;
mod archive_cmd;
mod purge_cmd;
mod i18n_cmd;
mod score_cmd;
mod chain_cmd;
mod compare_cmd;
mod history_cmd;
mod blast_cmd;
mod webhook_cmd;
mod simplify_cmd;
mod attest_cmd;
mod inventory_cmd;
mod legal_cmd;
mod dashboard_cmd;
mod enforce_cmd;
mod audit_log_cmd;
mod sbom_validate_cmd;
mod deps_snap_cmd;
mod update_deps_cmd;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "slicense")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(about = "A CLI tool for managing project licenses", long_about = None)]
pub struct Cli {
    /// Output format: human (default), json
    #[arg(long, global = true, default_value = "human")]
    pub format: String,

    /// Quiet mode: only output errors
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Disable colored output
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Offline mode: use cache only, no network requests
    #[arg(long, global = true)]
    pub offline: bool,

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
        /// Group dependencies by license type
        #[arg(long)]
        group_by_license: bool,
        /// Output format: tree, grouped, mermaid, dot
        #[arg(long, default_value = "tree")]
        format: String,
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
    /// Assess license risk for the project
    Risk {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate NOTICE / THIRD-PARTY files
    Notice {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Notice type (notice, third-party)
        #[arg(short, long, default_value = "notice")]
        r#type: String,
        /// Author name for THIRD-PARTY file
        #[arg(short, long)]
        author: Option<String>,
        /// Output file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Interactive project license setup wizard
    Init {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate CI/CD workflow templates
    Ci {
        #[command(subcommand)]
        action: CiAction,
    },
    /// Check source file license headers
    CheckHeaders {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Expected license type
        #[arg(short, long)]
        license: Option<String>,
    },
    /// One-line project health summary (CI-friendly)
    Summary {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// List dependencies with license details
    Deps {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Show license compatibility matrix
    Compat {
        /// License to check compatibility against
        license: String,
    },
    /// Manage slicense plugins
    Plugins {
        #[command(subcommand)]
        action: PluginsAction,
    },
    /// Check for outdated dependencies
    Outdated {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Compare dependency/license changes between snapshots or git revisions
    Diff {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Compare from snapshot file or git revision
        #[arg(long)]
        from: Option<String>,
        /// Compare to snapshot file or git revision
        #[arg(long)]
        to: Option<String>,
        /// Use git revisions instead of snapshot files
        #[arg(long)]
        git: bool,
    },
    /// Generate a shields.io badge for license/compliance status
    Badge {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Badge type: license, compliance, deps, risk
        #[arg(short, long, default_value = "license")]
        r#type: String,
        /// Output format: markdown, html, url
        #[arg(short, long, default_value = "markdown")]
        format: String,
    },
    /// Show locked version of a specific dependency
    Version {
        /// Package name to look up
        package: String,
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Trace why a dependency is in the project
    Why {
        /// Package name to trace
        package: String,
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate .slicense.lock to freeze license state for CI
    Lock {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Show project statistics and git history trends
    Stats {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Number of git samples
        #[arg(long, default_value = "10")]
        samples: usize,
    },
    /// Show license details or compare two licenses
    Info {
        /// SPDX license identifier
        license: String,
        /// Second license to compare against
        #[arg(long)]
        compare: Option<String>,
    },
    /// Manage license cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
    /// Apply or check a license policy file
    Policy {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Policy action
        #[command(subcommand)]
        action: PolicyAction,
    },
    /// Start REST API server
    Serve {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Port to listen on
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
    /// Migrate project to a new license
    Migrate {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Target SPDX license identifier
        target_license: String,
        /// Author name
        #[arg(short, long)]
        author: Option<String>,
        /// Year
        #[arg(short, long)]
        year: Option<String>,
        /// Dry run (no files modified)
        #[arg(long)]
        dry_run: bool,
    },
    /// Generate interactive HTML dependency graph
    Graph {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output HTML file path
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Open in browser
        #[arg(short, long)]
        open: bool,
    },
    /// Manage license templates
    Template {
        #[command(subcommand)]
        action: TemplateAction,
    },
    /// Download LICENSE files for all dependencies
    Download {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output directory for license files
        #[arg(short, long, default_value = "licenses")]
        output_dir: PathBuf,
        /// Overwrite existing files
        #[arg(short, long)]
        overwrite: bool,
    },
    /// Inspect a single dependency in detail
    Inspect {
        /// Package name to inspect
        package: String,
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Show full license text
        #[arg(long)]
        license_text: bool,
    },
    /// Sync license cache from upstream registries
    Sync {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Run performance benchmark
    Bench {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Number of iterations
        #[arg(short, long, default_value = "3")]
        iterations: usize,
    },
    /// Waive a package from compliance checks
    Waive {
        /// Package name to waive
        package: Option<String>,
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Reason for waiving
        #[arg(short, long)]
        reason: Option<String>,
        /// List all waived packages
        #[arg(long)]
        list: bool,
    },
    /// Merge detection results from multiple sub-projects (monorepo)
    Merge {
        /// Path to the monorepo root
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Add SPDX-License-Identifier to source files
    Annotate {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// SPDX license identifier to add (e.g. MIT, Apache-2.0)
        license: String,
        /// Dry run (no files modified)
        #[arg(long)]
        dry_run: bool,
    },
    /// Manage license registries
    Registry {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(subcommand)]
        action: RegistryAction,
    },
    /// Verify a dependency has the expected license (CI-friendly)
    Verify {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Package name
        package: String,
        /// Expected SPDX license identifier
        expected_license: String,
    },
    /// Remove all license declarations (opposite of migrate)
    Unlicense {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Dry run (no files modified)
        #[arg(long)]
        dry_run: bool,
    },
    /// Run compliance audit against a license whitelist
    Compliance {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Path to whitelist file (one license per line)
        #[arg(long)]
        whitelist: Option<PathBuf>,
        /// Inline whitelist (comma-separated license IDs)
        #[arg(long)]
        allow: Option<String>,
    },
    /// Generate shell completion scripts
    Completion {
        /// Output directory for completion scripts
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Validate LICENSE file against SPDX standard
    Validate {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate OSS attribution document (ATTRIBUTIONS.md)
    Export {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output file path
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Include full license text
        #[arg(long)]
        full_text: bool,
    },
    /// Background daemon monitoring license changes
    Guardian {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Poll interval in seconds
        #[arg(short, long, default_value = "60")]
        interval: u64,
        /// Send OS notifications on change
        #[arg(long)]
        notify: bool,
        /// Exit on first license change (for CI)
        #[arg(long)]
        exit: bool,
    },
    /// Translate license to human-readable summary
    Translate {
        /// SPDX license identifier (omit to list all)
        license: Option<String>,
    },
    /// Trace provenance of each dependency's license data
    Provenance {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Renew copyright years in LICENSE and source files
    Renew {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Target year (default: current year)
        #[arg(short, long)]
        year: Option<String>,
        /// Dry run (no files modified)
        #[arg(long)]
        dry_run: bool,
    },
    /// Interactive license review wizard
    Review {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output report file
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Auto-approve (flag copyleft only)
        #[arg(long)]
        auto_approve: bool,
    },
    /// Suggest a project license based on dependency licenses
    Suggest {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Explain what a license means for your specific project
    Explain {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// SPDX license identifier to explain
        license: String,
    },
    /// Lookup SPDX license database
    Lookup {
        /// SPDX license identifier or keyword to search
        query: Option<String>,
    },
    /// Classify dependencies by license category
    Classify {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Show license health checklist (what needs attention)
    Todo {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Convert between SBOM/report formats
    Convert {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Source format: spdx, cyclonedx, json, csv, markdown
        #[arg(short, long)]
        from: String,
        /// Target format: spdx, cyclonedx, json, csv, markdown
        #[arg(short, long)]
        to: String,
        /// Output file path
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Compute SHA256 license state fingerprint (for CI)
    Digest {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Archive LICENSE files into a single zip
    Archive {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output zip path
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Include SPDX index from source files
        #[arg(long)]
        include_source: bool,
    },
    /// Deep cleanup of generated/temporary files
    Purge {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Clear license cache
        #[arg(long)]
        cache: bool,
        /// Remove snapshots
        #[arg(long)]
        snapshots: bool,
        /// Remove generated reports
        #[arg(long)]
        reports: bool,
        /// Remove everything (cache + snapshots + reports + lockfiles)
        #[arg(long)]
        all: bool,
        /// Dry run (show what would be removed)
        #[arg(long)]
        dry_run: bool,
    },
    /// View / set CLI language (internationalization)
    I18n {
        #[command(subcommand)]
        action: I18nAction,
    },
    /// License health score (0-100)
    Score {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Trace copyleft/unknown dependency chains
    Chain {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Show unknown licenses too
        #[arg(long)]
        all: bool,
    },
    /// Compare two licenses side by side
    Compare {
        /// First SPDX license identifier
        license1: String,
        /// Second SPDX license identifier
        license2: String,
        /// Path to the project directory (for context)
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// Git history of license-related changes
    History {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Max commits to show
        #[arg(short, long, default_value = "20")]
        limit: usize,
    },
    /// License blast radius simulation
    Blast {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// SPDX license to simulate
        license: String,
        /// Optional package name
        #[arg(short, long)]
        package: Option<String>,
    },
    /// HTTP webhook for on-demand license checks
    Webhook {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Port to listen on
        #[arg(short, long, default_value = "9090")]
        port: u16,
    },
    /// Detect redundant/equivalent license groups
    Simplify {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate in-toto supply chain attestation
    Attest {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output attestation file
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Author identity for the attestation
        #[arg(short, long)]
        identity: Option<String>,
    },
    /// Full file-level license inventory
    Inventory {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output CSV file
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Include files that already have headers
        #[arg(long)]
        include_ok: bool,
    },
    /// Generate legal document suite
    Legal {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output directory
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Author/organization name
        #[arg(short, long)]
        author: Option<String>,
    },
    /// Terminal dashboard with all metrics
    Dashboard {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Strict enforcement against .slicense.lock baseline
    Enforce {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Fail on unknown licenses
        #[arg(long)]
        fail_on_unknown: bool,
        /// Fail on copyleft licenses
        #[arg(long)]
        fail_on_copyleft: bool,
    },
    /// Persistent audit log
    AuditLog {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(subcommand)]
        action: LogAction,
    },
    /// Validate existing SBOM file
    SbomValidate {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Path to SBOM file (auto-detected if omitted)
        #[arg(short, long)]
        sbom: Option<PathBuf>,
    },
    /// Snapshot management for license tracking
    Snapshot {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        #[command(subcommand)]
        action: SnapAction,
    },
    /// Update dependencies and re-check licenses
    UpdateDeps {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Dry run (show what would change)
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
pub enum CacheAction {
    /// Clear all cached license data
    Clear,
    /// Show cache statistics
    Stats,
}

#[derive(Subcommand)]
pub enum PolicyAction {
    /// Apply a policy file and generate configuration
    Apply {
        /// Path to the policy YAML file
        policy_file: PathBuf,
    },
    /// Check project against a policy file
    Check {
        /// Path to the policy YAML file
        policy_file: PathBuf,
    },
}

#[derive(Subcommand)]
pub enum TemplateAction {
    /// List available templates
    List,
    /// Show template content
    Show {
        /// Template name
        name: String,
    },
    /// Edit a template (creates local copy)
    Edit {
        /// Template name
        name: String,
    },
    /// Initialize custom templates directory
    Init {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
pub enum RegistryAction {
    /// List all registries (built-in and custom)
    List,
    /// Add a custom registry
    Add {
        /// Registry name
        name: String,
        /// Registry URL
        url: String,
        /// Ecosystem (cargo, npm, pip, go, maven)
        #[arg(short, long)]
        ecosystem: Option<String>,
    },
    /// Remove a custom registry
    Remove {
        /// Registry name
        name: String,
    },
}

#[derive(Subcommand)]
pub enum PluginsAction {
    /// List installed plugins
    List,
    /// Install a plugin
    Install {
        /// Plugin name
        name: String,
        /// Plugin URL (optional)
        #[arg(long)]
        url: Option<String>,
    },
    /// Uninstall a plugin
    Uninstall {
        /// Plugin name
        name: String,
    },
}

#[derive(Subcommand)]
pub enum CiAction {
    /// Generate GitHub Actions workflow
    GitHub {
        /// Output directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Generate GitLab CI configuration
    Gitlab {
        /// Output directory
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Initialize configuration file
    Init {
        /// Path to the project directory
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Policy preset: enterprise, startup, permissive
        #[arg(long)]
        preset: Option<String>,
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

#[derive(Subcommand, Clone)]
pub enum I18nAction {
    /// List available languages
    List,
    /// Show current language setting
    Show,
    /// Switch to a language (en, zh)
    Set {
        /// Language code
        lang: String,
    },
}

#[derive(Subcommand)]
pub enum LogAction {
    /// Record current license state
    Record,
    /// Show audit log history
    Show {
        /// Max entries to show
        #[arg(short, long, default_value = "20")]
        limit: usize,
    },
    /// Clear all audit records
    Clear,
}

#[derive(Subcommand)]
pub enum SnapAction {
    /// Create a new snapshot
    Create {
        /// Snapshot name (default: timestamp)
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Compare two snapshots
    Diff {
        /// From snapshot name
        from: String,
        /// To snapshot name
        to: String,
    },
    /// List all snapshots
    List,
    /// Export a snapshot to a file
    Export {
        /// Snapshot name
        snap: String,
        /// Output file path
        #[arg(short, long)]
        output: PathBuf,
    },
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    // 初始化输出配置
    let output_format = match cli.format.as_str() {
        "json" => crate::output::OutputFormat::Json,
        _ => {
            if cli.quiet {
                crate::output::OutputFormat::Quiet
            } else {
                crate::output::OutputFormat::Human
            }
        }
    };
    crate::output::init(output_format, cli.no_color);

    // 如果启用了颜色，设置环境变量
    if cli.no_color {
        colored::control::set_override(false);
    }

    // 初始化离线模式
    crate::output::init_offline(cli.offline);

    match cli.command {
        Commands::Detect { path, format, ci } => detect::run(path, format, ci).await,
        Commands::Generate { license, author, year, project, output, template } => {
            generate::run(license, author, year, project, output, template).await
        }
        Commands::Check { path, strict, ci } => check::run(path, strict, ci).await,
        Commands::Report { path, format, output } => report::run(path, format, output).await,
        Commands::Fix { path, license, author } => fix_cmd::run(path, license, author).await,
        Commands::Tree { path, group_by_license, format } => tree_cmd::run(path, group_by_license, format).await,
        Commands::Scan { path, depth } => scan_cmd::run(path, depth).await,
        Commands::Sbom { path, format, output } => sbom_cmd::run(path, format, output).await,
        Commands::Audit { path, save, compare, snapshot } => audit_cmd::run(path, save, compare, snapshot).await,
        Commands::Web { path, port } => web_cmd::run(path, port).await,
        Commands::Config { action } => config_cmd::run(action).await,
        Commands::Tui { path } => tui_cmd::run(path).await,
        Commands::Watch { path } => watch_cmd::run(path).await,
        Commands::Hooks { action } => hooks_cmd::run(action).await,
        Commands::Risk { path } => risk_cmd::run(path).await,
        Commands::Notice { path, r#type, author, output } => notice_cmd::run(path, r#type, author, output).await,
        Commands::Init { path } => init_cmd::run(path).await,
        Commands::Ci { action } => ci_cmd::run(action).await,
        Commands::CheckHeaders { path, license } => headers_cmd::run(path, license).await,
        Commands::Summary { path } => summary_cmd::run(path).await,
        Commands::Deps { path } => deps_cmd::run(path).await,
        Commands::Compat { license } => compat_cmd::run(license).await,
        Commands::Plugins { action } => {
            let action = match action {
                PluginsAction::List => plugins_cmd::PluginsAction::List,
                PluginsAction::Install { name, url } => plugins_cmd::PluginsAction::Install { name, url },
                PluginsAction::Uninstall { name } => plugins_cmd::PluginsAction::Uninstall { name },
            };
            plugins_cmd::run(action).await
        }
        Commands::Outdated { path } => outdated_cmd::run(path).await,
        Commands::Diff { path, from, to, git } => diff_cmd::run(path, from, to, git).await,
        Commands::Badge { path, r#type, format } => badge_cmd::run(path, r#type, format).await,
        Commands::Version { path, package } => version_cmd::run(path, package).await,
        Commands::Why { path, package } => why_cmd::run(path, package).await,
        Commands::Lock { path } => lock_cmd::run(path).await,
        Commands::Stats { path, samples } => stats_cmd::run(path, samples).await,
        Commands::Info { license, compare } => info_cmd::run(license, compare).await,
        Commands::Cache { action } => cache_cmd::run(action).await,
        Commands::Policy { path, action } => policy_cmd::run(path, action).await,
        Commands::Serve { path, port } => serve_cmd::run(path, port).await,
        Commands::Migrate { path, target_license, author, year, dry_run } => {
            migrate_cmd::run(path, target_license, author, year, dry_run).await
        }
        Commands::Graph { path, output, open } => graph_cmd::run(path, output, open).await,
        Commands::Template { action } => template_cmd::run(action),
        Commands::Download { path, output_dir, overwrite } => {
            download_cmd::run(path, output_dir, overwrite).await
        }
        Commands::Inspect { path, package, license_text } => {
            inspect_cmd::run(path, package, license_text).await
        }
        Commands::Sync { path } => sync_cmd::run(path).await,
        Commands::Bench { path, iterations } => bench_cmd::run(path, iterations).await,
        Commands::Waive { path, package, reason, list } => {
            waive_cmd::run(path, package, reason, list)
        }
        Commands::Merge { path } => merge_cmd::run(path).await,
        Commands::Annotate { path, license, dry_run } => {
            annotate_cmd::run(path, license, dry_run)
        }
        Commands::Registry { path, action } => registry_cmd::run(path, action),
        Commands::Verify { path, package, expected_license } => {
            verify_cmd::run(path, package, expected_license).await
        }
        Commands::Unlicense { path, dry_run } => unlicense_cmd::run(path, dry_run),
        Commands::Compliance { path, whitelist, allow } => {
            compliance_cmd::run(path, whitelist, allow).await
        }
        Commands::Completion { output } => completion_cmd::run(output),
        Commands::Validate { path } => validate_cmd::run(path),
        Commands::Export { path, output, full_text } => {
            export_cmd::run(path, output, full_text).await
        }
        Commands::Guardian { path, interval, notify, exit } => {
            guardian_cmd::run(path, Some(interval), notify, exit)
        }
        Commands::Translate { license } => translate_cmd::run(license),
        Commands::Provenance { path } => provenance_cmd::run(path).await,
        Commands::Renew { path, year, dry_run } => renew_cmd::run(path, year, dry_run),
        Commands::Review { path, output, auto_approve } => {
            review_cmd::run(path, output, auto_approve).await
        }
        Commands::Suggest { path } => suggest_cmd::run(path).await,
        Commands::Explain { path, license } => explain_cmd::run(path, license).await,
        Commands::Lookup { query } => lookup_cmd::run(query),
        Commands::Classify { path } => classify_cmd::run(path).await,
        Commands::Todo { path } => todo_cmd::run(path).await,
        Commands::Convert { path, from, to, output } => {
            convert_cmd::run(path, from, to, output).await
        }
        Commands::Digest { path } => digest_cmd::run(path).await,
        Commands::Archive { path, output, include_source } => {
            archive_cmd::run(path, output, include_source)
        }
        Commands::Purge { path, cache, snapshots, reports, all, dry_run } => {
            purge_cmd::run(path, cache, snapshots, reports, all, dry_run)
        }
        Commands::I18n { action } => i18n_cmd::run(action),
        Commands::Score { path } => score_cmd::run(path).await,
        Commands::Chain { path, all } => chain_cmd::run(path, all).await,
        Commands::Compare { license1, license2, path } => compare_cmd::run(license1, license2, path),
        Commands::History { path, limit } => history_cmd::run(path, Some(limit)),
        Commands::Blast { path, license, package } => {
            blast_cmd::run(path, license, package).await
        }
        Commands::Webhook { path, port } => webhook_cmd::run(path, port),
        Commands::Simplify { path } => simplify_cmd::run(path).await,
        Commands::Attest { path, output, identity } => {
            attest_cmd::run(path, output, identity).await
        }
        Commands::Inventory { path, output, include_ok } => {
            inventory_cmd::run(path, output, include_ok)
        }
        Commands::Legal { path, output, author } => {
            legal_cmd::run(path, output, author).await
        }
        Commands::Dashboard { path } => dashboard_cmd::run(path).await,
        Commands::Enforce { path, fail_on_unknown, fail_on_copyleft } => {
            enforce_cmd::run(path, fail_on_unknown, fail_on_copyleft).await
        }
        Commands::AuditLog { path, action } => audit_log_cmd::run(path, action),
        Commands::SbomValidate { path, sbom } => sbom_validate_cmd::run(path, sbom),
        Commands::Snapshot { path, action } => deps_snap_cmd::run(path, action),
        Commands::UpdateDeps { path, dry_run } => update_deps_cmd::run(path, dry_run).await,
    }
}