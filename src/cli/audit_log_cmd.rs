use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::LogAction;

const LOG_FILE: &str = ".slicense-audit-log.json";

pub fn run(path: PathBuf, action: LogAction) -> Result<()> {
    match action {
        LogAction::Record => run_record(path),
        LogAction::Show { limit } => run_show(path, limit),
        LogAction::Clear => run_clear(path),
    }
}

fn get_log_path(path: &PathBuf) -> PathBuf {
    path.join(LOG_FILE)
}

fn load_log(path: &PathBuf) -> Vec<AuditRecord> {
    let log_path = get_log_path(path);
    if log_path.exists() {
        let content = std::fs::read_to_string(&log_path).unwrap_or_default();
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    }
}

fn save_log(path: &PathBuf, records: &[AuditRecord]) -> Result<()> {
    let log_path = get_log_path(path);
    let json = serde_json::to_string_pretty(records)?;
    std::fs::write(&log_path, json)?;
    Ok(())
}

fn run_record(path: PathBuf) -> Result<()> {
    let rt = tokio::runtime::Runtime::new()?;
    let project = rt.block_on(async {
        let mut detector = LicenseDetector::new()?;
        detector.detect(&path).await
    })?;

    let mut records = load_log(&path);

    let copyleft = project.dependencies.iter()
        .filter(|d| d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false))
        .count();
    let unknown = project.dependencies.iter()
        .filter(|d| d.license.is_none())
        .count();

    let record = AuditRecord {
        timestamp: chrono::Utc::now().to_rfc3339(),
        project_name: project.name.clone(),
        total_deps: project.dependencies.len(),
        copyleft_count: copyleft,
        unknown_count: unknown,
        project_license: project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
        status: if copyleft == 0 && unknown == 0 { "clean".to_string() } else { "issues".to_string() },
    };

    records.push(record);
    save_log(&path, &records)?;

    println!("  {} Audit record saved ({})", "✓".green().bold(), records.len());
    Ok(())
}

fn run_show(path: PathBuf, limit: usize) -> Result<()> {
    let records = load_log(&path);

    if matches!(output::format(), output::OutputFormat::Json) {
        output::json(&records);
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  Audit Log", "📜".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();

        let shown: Vec<_> = records.iter().rev().take(limit).collect();

        if shown.is_empty() {
            println!("  No audit records found. Run `slicense audit-log record` first.");
        } else {
            for r in shown.iter().rev() {
                let status_icon = if r.status == "clean" { "✅".green() } else { "⚠️".yellow() };
                println!(
                    "  {}  {}  {} deps  (cp:{}, un:{})  {}",
                    status_icon,
                    r.timestamp.dimmed(),
                    r.total_deps.to_string().cyan(),
                    r.copyleft_count,
                    r.unknown_count,
                    r.status.bold(),
                );
            }
            println!();
            println!("  Total records: {}", records.len());
        }
    }
    Ok(())
}

fn run_clear(path: PathBuf) -> Result<()> {
    save_log(&path, &[])?;
    println!("  {} Audit log cleared", "✓".green().bold());
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct AuditRecord {
    timestamp: String,
    project_name: String,
    total_deps: usize,
    copyleft_count: usize,
    unknown_count: usize,
    project_license: String,
    status: String,
}
