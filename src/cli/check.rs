use crate::config::SlicenseConfig;
use crate::core::{CompatibilityChecker, LicenseDetector};
use crate::ci::CiRunner;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, strict: bool, ci: bool) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;

    println!("{}: {}", i18n::t("check.checking").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let checker = CompatibilityChecker::new(strict);
    let report = checker.check(&project)?;

    if ci {
        let ci_runner = CiRunner::new(config);
        let result = ci_runner.run_check(&project, &report)?;
        ci_runner.print_result(&result);

        if !result.success {
            std::process::exit(1);
        }
    } else {
        println!("\n{}", format!("=== {} ===", i18n::t("check.checking")).bold().green());
        println!("{}: {}", i18n::t("common.project").bold(), report.project_name);

        if report.is_compatible {
            println!("{}: {}", i18n::t("check.status").bold(), i18n::t("check.compatible").green().bold());
        } else {
            println!("{}: {}", i18n::t("check.status").bold(), i18n::t("check.incompatible").red().bold());
        }

        if !report.errors.is_empty() {
            println!("\n{}:", i18n::t("check.errors").red().bold());
            for error in &report.errors {
                println!("  ✗ {} ({}) ↔ {} ({})", error.package1, error.license1, error.package2, error.license2);
                println!("    {}", error.reason.red());
            }
        }

        if !report.warnings.is_empty() {
            println!("\n{}:", i18n::t("check.warnings").yellow().bold());
            for warning in &report.warnings {
                println!("  ⚠ {} [{}]: {}", warning.package, warning.license, warning.message.yellow());
            }
        }

        if !report.suggestions.is_empty() {
            println!("\n{}:", i18n::t("check.suggestions").cyan().bold());
            for suggestion in &report.suggestions {
                println!("  → {}", suggestion.cyan());
            }
        }
    }

    Ok(())
}
