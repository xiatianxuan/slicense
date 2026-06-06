use crate::core::LicenseDetector;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, package: String, expected_license: String) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let dep = project
        .dependencies
        .iter()
        .find(|d| d.name == package)
        .with_context(|| format!("Package '{}' not found", package))?;

    let actual = dep
        .license
        .as_ref()
        .map(|l| l.to_string())
        .unwrap_or_else(|| "UNKNOWN".to_string());

    let passed = actual.to_uppercase() == expected_license.to_uppercase()
        || actual.replace("-", "").to_uppercase() == expected_license.replace("-", "").to_uppercase();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct VerifyOutput {
            package: String,
            version: String,
            expected: String,
            actual: String,
            passed: bool,
        }
        output::json(&VerifyOutput {
            package,
            version: dep.version.clone(),
            expected: expected_license,
            actual,
            passed,
        });
    } else {
        if passed {
            println!(
                "{} {} v{} — {} {}",
                "✓".green().bold(),
                dep.name.bold(),
                dep.version,
                actual.green(),
                "(matches expected)".dimmed()
            );
        } else {
            println!(
                "{} {} v{} — expected {}, got {}",
                "✗".red().bold(),
                dep.name.bold(),
                dep.version,
                expected_license.red(),
                actual.red(),
            );
            std::process::exit(1);
        }
    }

    Ok(())
}
