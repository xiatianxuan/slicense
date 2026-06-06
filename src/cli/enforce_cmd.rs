use crate::core::LicenseDetector;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, fail_on_unknown: bool, fail_on_copyleft: bool) -> Result<()> {
    let lock_path = path.join(".slicense.lock");
    if !lock_path.exists() {
        anyhow::bail!(".slicense.lock not found — run `slicense lock` first to create a baseline");
    }

    let lock_content = std::fs::read_to_string(&lock_path)
        .context("Failed to read .slicense.lock")?;
    let baseline: LockBaseline = serde_json::from_str(&lock_content)
        .context("Failed to parse .slicense.lock — is it valid JSON?")?;

    // 检测当前状态
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut violations = Vec::new();
    let mut new_deps = Vec::new();

    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());

        if let Some(baseline_entry) = baseline.dependencies.iter().find(|b| b.name == dep.name) {
            // 检查许可证是否变更
            if baseline_entry.license != lic {
                violations.push(Violation {
                    package: dep.name.clone(),
                    kind: "license_changed".to_string(),
                    expected: baseline_entry.license.clone(),
                    actual: lic.clone(),
                });
            }
            // 检查版本是否变更
            if baseline_entry.version != dep.version {
                violations.push(Violation {
                    package: dep.name.clone(),
                    kind: "version_changed".to_string(),
                    expected: baseline_entry.version.clone(),
                    actual: dep.version.clone(),
                });
            }
        } else {
            new_deps.push(dep.name.clone());
        }

        // 严格模式：检查 unknown
        if fail_on_unknown && lic == "UNKNOWN" && !new_deps.contains(&dep.name) {
            violations.push(Violation {
                package: dep.name.clone(),
                kind: "unknown_license".to_string(),
                expected: "known license".to_string(),
                actual: "UNKNOWN".to_string(),
            });
        }

        // 严格模式：检查 copyleft
        if fail_on_copyleft && dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
            && !new_deps.contains(&dep.name) {
            violations.push(Violation {
                package: dep.name.clone(),
                kind: "copyleft_found".to_string(),
                expected: "permissive license".to_string(),
                actual: lic,
            });
        }
    }

    // 检查已删除的依赖
    let current_names: std::collections::HashSet<_> = project.dependencies.iter().map(|d| &d.name).collect();
    let removed: Vec<_> = baseline.dependencies.iter()
        .filter(|b| !current_names.contains(&b.name))
        .map(|b| b.name.clone())
        .collect();

    let passed = violations.is_empty() && new_deps.is_empty() && removed.is_empty();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct EnforceOutput {
            passed: bool,
            violations: Vec<Violation>,
            new_deps: Vec<String>,
            removed_deps: Vec<String>,
            baseline_version: String,
        }
        output::json(&EnforceOutput {
            passed,
            violations,
            new_deps: new_deps.clone(),
            removed_deps: removed,
            baseline_version: baseline.version.unwrap_or_default(),
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!(
            "  {}  {}",
            if passed { "✓".green() } else { "✗".red() }.bold(),
            "License Enforcement".bold()
        );
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  Baseline: {}", lock_path.display());
        println!("  Current:  {} dependencies", project.dependencies.len());
        println!();

        if violations.is_empty() && new_deps.is_empty() && removed.is_empty() {
            println!("  {} Project matches baseline — all clear!", "✅".green().bold());
        } else {
            if !violations.is_empty() {
                println!("  {}:", "Violations".red().bold());
                for v in &violations {
                    println!(
                        "    ✗ {} — {} changed: {} → {}",
                        v.package.bold(),
                        v.kind,
                        v.expected.dimmed(),
                        v.actual.red()
                    );
                }
                println!();
            }
            if !new_deps.is_empty() {
                println!("  {}:", "New dependencies (not in baseline)".yellow().bold());
                for n in &new_deps {
                    println!("    + {}", n);
                }
                println!();
            }
            if !removed.is_empty() {
                println!("  {}:", "Removed dependencies".yellow().bold());
                for r in &removed {
                    println!("    − {}", r);
                }
            }
        }
    }

    if !passed {
        std::process::exit(1);
    }
    Ok(())
}

#[derive(Serialize, serde::Deserialize)]
struct LockBaseline {
    version: Option<String>,
    dependencies: Vec<LockDep>,
}

#[derive(Serialize, serde::Deserialize)]
struct LockDep {
    name: String,
    version: String,
    license: String,
}

#[derive(Serialize)]
struct Violation {
    package: String,
    kind: String,
    expected: String,
    actual: String,
}
