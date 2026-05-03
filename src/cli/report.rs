use crate::core::{LicenseDetector, ReportGenerator};
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, format: String, output: Option<PathBuf>) -> Result<()> {
    println!("{}: {}", i18n::t("report.generating").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let report = ReportGenerator::generate_report(&project);

    match format.to_lowercase().as_str() {
        "markdown" | "md" => {
            let content = ReportGenerator::export_markdown(&report, output.as_deref())?;
            if output.is_some() {
                println!("{}", format!("✓ {}", i18n::t("report.generated")).green().bold());
            } else {
                println!("{}", content);
            }
        }
        "json" => {
            let content = ReportGenerator::export_json(&report, output.as_deref())?;
            if output.is_some() {
                println!("{}", format!("✓ {}", i18n::t("report.generated")).green().bold());
            } else {
                println!("{}", content);
            }
        }
        "csv" => {
            let content = ReportGenerator::export_csv(&report, output.as_deref())?;
            if output.is_some() {
                println!("{}", format!("✓ {}", i18n::t("report.generated")).green().bold());
            } else {
                println!("{}", content);
            }
        }
        "html" => {
            let content = ReportGenerator::export_html(&report, output.as_deref())?;
            if output.is_some() {
                println!("{}", format!("✓ {}", i18n::t("report.generated")).green().bold());
            } else {
                println!("{}", content);
            }
        }
        _ => {
            anyhow::bail!("{}: {}. Use markdown, json, csv, or html", i18n::t("error.unsupported_format"), format);
        }
    }

    if let Some(output_path) = output {
        println!("  {}: {}", i18n::t("common.output"), output_path.display());
    }

    // 打印摘要
    println!("\n{}", format!("=== {} ===", i18n::t("report.summary")).bold().green());
    println!("{}: {} v{}", i18n::t("common.project").bold(), report.project_name, report.project_version);
    println!(
        "{}: {}",
        i18n::t("common.license").bold(),
        report.project_license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string()).cyan()
    );
    println!("{}: {}", i18n::t("report.total_deps"), report.summary.total_dependencies);
    println!("{}: {}", i18n::t("report.direct_deps"), report.summary.direct_dependencies);
    println!("{}: {}", i18n::t("report.transitive_deps"), report.summary.transitive_dependencies);

    if report.summary.has_copyleft {
        println!(
            "\n  ⚠ {}: {}",
            i18n::t("report.copyleft_detected").yellow(),
            report.summary.copyleft_packages.join(", ").yellow()
        );
    }

    if !report.summary.unknown_licenses.is_empty() {
        println!(
            "\n  ❓ {}: {}",
            i18n::t("report.unknown_licenses").yellow(),
            report.summary.unknown_licenses.join(", ").yellow()
        );
    }

    println!("\n{}:", i18n::t("report.license_dist").bold());
    let mut sorted: Vec<_> = report.summary.license_distribution.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));
    for (license, count) in sorted {
        println!("  {}: {}", license, count);
    }

    Ok(())
}
