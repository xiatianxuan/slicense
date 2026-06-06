use crate::core::{CompatibilityChecker, LicenseDetector};
use crate::output;
use crate::risk::RiskScorer;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct Summary {
    pub project: String,
    pub version: String,
    pub license: String,
    pub total_deps: usize,
    pub direct_deps: usize,
    pub unknown_licenses: usize,
    pub copyleft_count: usize,
    pub compatible: bool,
    pub risk_level: String,
    pub risk_score: u32,
    pub status: String,
}

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let checker = CompatibilityChecker::new(false);
    let report = checker.check(&project)?;
    let risk = RiskScorer::assess(&project);

    let unknown = project.dependencies.iter().filter(|d| d.license.is_none()).count();
    let copyleft = project.dependencies.iter()
        .filter(|d| d.license.as_ref().map_or(false, |l| l.is_copyleft()))
        .count();
    let direct = project.dependencies.iter().filter(|d| d.is_direct).count();

    let status = if !report.is_compatible {
        "FAIL".to_string()
    } else if unknown > 0 || risk.overall_level >= crate::risk::RiskLevel::High {
        "WARN".to_string()
    } else {
        "OK".to_string()
    };

    let summary = Summary {
        project: project.name.clone(),
        version: project.version.clone(),
        license: project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string()),
        total_deps: project.dependencies.len(),
        direct_deps: direct,
        unknown_licenses: unknown,
        copyleft_count: copyleft,
        compatible: report.is_compatible,
        risk_level: risk.overall_level.to_string(),
        risk_score: risk.overall_score,
        status: status.clone(),
    };

    if output::format() == output::OutputFormat::Json {
        output::json(&summary);
        return Ok(());
    }

    // 一行紧凑输出
    let status_str = match status.as_str() {
        "OK" => status.green().bold(),
        "WARN" => status.yellow().bold(),
        "FAIL" => status.red().bold(),
        _ => status.normal(),
    };

    let license_str = &summary.license;
    let risk_str = match summary.risk_level.as_str() {
        "LOW" => summary.risk_level.green(),
        "MEDIUM" => summary.risk_level.yellow(),
        "HIGH" | "CRITICAL" => summary.risk_level.red(),
        _ => summary.risk_level.normal(),
    };

    println!(
        "[{}] {} v{} | {} | deps: {} ({} direct) | risk: {} ({}) | unknown: {} | copyleft: {}",
        status_str,
        summary.project,
        summary.version,
        license_str.cyan(),
        summary.total_deps,
        summary.direct_deps,
        risk_str,
        summary.risk_score,
        if unknown > 0 { unknown.to_string().yellow() } else { unknown.to_string().green() },
        if copyleft > 0 { copyleft.to_string().yellow() } else { copyleft.to_string().green() },
    );

    if status == "FAIL" {
        std::process::exit(1);
    }

    Ok(())
}
