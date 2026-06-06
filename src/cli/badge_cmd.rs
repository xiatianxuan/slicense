use crate::core::{LicenseDetector, CompatibilityChecker};
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf, badge_type: String, output_format: String) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    match badge_type.as_str() {
        "license" => {
            let lic = project
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "Unknown".to_string());
            let color = match project.license.as_ref().map(|l| l.is_copyleft()) {
                Some(true) => "orange",
                Some(false) => "blue",
                None => "lightgrey",
            };
            let url = format!(
                "https://img.shields.io/badge/license-{}-{}",
                lic.replace('-', "--"),
                color
            );
            print_badge(&url, &lic, &output_format);
        }
        "compliance" => {
            let checker = CompatibilityChecker::new(false);
            let report = checker.check(&project)?;
            let (label, color) = if !report.errors.is_empty() {
                ("failing", "red")
            } else if !report.warnings.is_empty() {
                ("warning", "yellow")
            } else {
                ("passing", "green")
            };
            let url = format!(
                "https://img.shields.io/badge/license_compliance-{}-{}",
                label, color
            );
            print_badge(&url, label, &output_format);
        }
        "deps" => {
            let count = project.dependencies.len();
            let url = format!(
                "https://img.shields.io/badge/dependencies-{}-blue",
                count
            );
            print_badge(&url, &count.to_string(), &output_format);
        }
        "risk" => {
            let risk = crate::risk::RiskScorer::assess(&project);
            let (label, color) = match risk.overall_level {
                crate::risk::RiskLevel::Low => ("low", "green"),
                crate::risk::RiskLevel::Medium => ("medium", "yellow"),
                crate::risk::RiskLevel::High => ("high", "orange"),
                crate::risk::RiskLevel::Critical => ("critical", "red"),
            };
            let url = format!(
                "https://img.shields.io/badge/license_risk-{}-{}",
                label, color
            );
            print_badge(&url, label, &output_format);
        }
        _ => {
            anyhow::bail!(
                "Unknown badge type '{}'. Use: license, compliance, deps, risk",
                badge_type
            );
        }
    }

    Ok(())
}

fn print_badge(url: &str, label: &str, format: &str) {
    match format {
        "markdown" => {
            println!("[![{}]({})]({})", label, url, url);
        }
        "html" => {
            println!(
                r#"<img src="{}" alt="{}">"#,
                url, label
            );
        }
        _ => {
            // "url" or plain
            println!("{}", url);
        }
    }
}
