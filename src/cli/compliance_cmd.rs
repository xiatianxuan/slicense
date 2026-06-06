use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    whitelist_path: Option<PathBuf>,
    whitelist_str: Option<String>,
) -> Result<()> {
    // 加载合规白名单
    let whitelist = if let Some(fp) = whitelist_path {
        let content = std::fs::read_to_string(&fp)?;
        parse_whitelist(&content)?
    } else if let Some(s) = whitelist_str {
        parse_whitelist(&s)?
    } else {
        // 从配置加载
        let config = crate::config::SlicenseConfig::load(&path)?;
        config.ci.allowed_licenses.clone()
    };

    if whitelist.is_empty() {
        anyhow::bail!("Compliance whitelist is empty — no licenses are allowed!");
    }

    // 检测项目
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut compliant = 0usize;
    let mut violations: Vec<ComplianceViolation> = Vec::new();
    let mut unknown_license = 0usize;

    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());

        if lic == "UNKNOWN" {
            unknown_license += 1;
            violations.push(ComplianceViolation {
                package: dep.name.clone(),
                version: dep.version.clone(),
                license: lic,
                reason: "Unknown license".to_string(),
            });
            continue;
        }

        let allowed = whitelist.iter().any(|w| {
            w.to_uppercase() == lic.to_uppercase() || w.to_uppercase() == "*"
        });

        if allowed {
            compliant += 1;
        } else {
            violations.push(ComplianceViolation {
                package: dep.name.clone(),
                version: dep.version.clone(),
                license: lic,
                reason: "Not in compliance whitelist".to_string(),
            });
        }
    }

    // 汇总
    let total = project.dependencies.len();
    let pass_rate = if total > 0 {
        compliant as f64 / total as f64 * 100.0
    } else {
        100.0
    };
    let passed = violations.is_empty();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ComplianceOutput {
            passed: bool,
            total_deps: usize,
            compliant: usize,
            violations: usize,
            unknown_license: usize,
            pass_rate: f64,
            whitelist_size: usize,
            violation_details: Vec<ComplianceViolation>,
        }
        output::json(&ComplianceOutput {
            passed,
            total_deps: total,
            compliant,
            violations: violations.len(),
            unknown_license,
            pass_rate,
            whitelist_size: whitelist.len(),
            violation_details: violations,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!(
            "  {} {}",
            "Compliance Audit".bold(),
            if passed { "✓ PASSED".green() } else { "✗ FAILED".red() }
        );
        println!("{}", "════════════════════════════════════".bold());

        println!();
        println!("  Whitelist: {} license(s)", whitelist.len());
        for w in &whitelist {
            println!("    • {}", w.cyan());
        }

        println!();
        println!("  {}: {}", "Results".bold(), format!("{}/{} compliant", compliant, total));
        if unknown_license > 0 {
            println!("  {}: {} deps", "Unknown license".yellow().bold(), unknown_license);
        }
        println!("  Pass rate: {:.1}%", pass_rate);

        if !violations.is_empty() {
            println!();
            println!("  {}:", "Violations".red().bold());
            for v in &violations {
                println!(
                    "    {}  {} v{} [{}] — {}",
                    "✗".red(),
                    v.package.bold(),
                    v.version.dimmed(),
                    v.license.red(),
                    v.reason.dimmed()
                );
            }
        }

        if !passed {
            std::process::exit(1);
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct ComplianceViolation {
    package: String,
    version: String,
    license: String,
    reason: String,
}

fn parse_whitelist(content: &str) -> Result<Vec<String>> {
    Ok(content
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("//"))
        .map(|l| l.to_string())
        .collect())
}
