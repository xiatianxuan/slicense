use crate::core::LicenseDetector;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 统计许可证分布
    let mut counts: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        counts.entry(lic).or_default().push(dep.name.clone());
    }

    // 检测功能等价的许可证组
    let equiv_groups = get_equivalent_groups();

    let mut suggestions = Vec::new();
    for group in &equiv_groups {
        let found: Vec<(&str, Vec<String>)> = group.iter()
            .filter_map(|lic| counts.get(*lic).map(|deps| (*lic, deps.clone())))
            .collect();

        if found.len() >= 2 {
            let total_deps: usize = found.iter().map(|(_, d)| d.len()).sum();
            let best = group[0]; // 推荐统一的许可证
            suggestions.push(SimplifySuggestion {
                equivalent_licenses: group.iter().map(|s| s.to_string()).collect(),
                recommended: best.to_string(),
                total_deps,
                details: found.into_iter().map(|(lic, deps)| {
                    LicenseGroup { license: lic.to_string(), count: deps.len() }
                }).collect(),
            });
        }
    }

    // 建议统一策略
    let mut total_reducible = 0usize;
    for s in &suggestions {
        total_reducible += s.details.iter().map(|d| d.count).sum::<usize>() - s.details.iter().map(|d| d.count).max().unwrap_or(0);
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct SimplifyOutput {
            suggestions: Vec<SimplifySuggestion>,
            reducible_deps: usize,
            license_count_before: usize,
        }
        output::json(&SimplifyOutput {
            suggestions,
            reducible_deps: total_reducible,
            license_count_before: counts.len(),
        });
    } else {
        println!("{}", "══════════════════════════════════════════════".bold());
        println!("  {}  License Simplification", "🔧".bold());
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();

        // 当前状态
        println!("  {}:", "Current license landscape".bold());
        let total_deps = project.dependencies.len();
        for (lic, deps) in &counts {
            let lt = LicenseType::from_str(lic);
            let icon = if lt.is_copyleft() { "⛓" } else { "✓" };
            println!("    {} {:18} {:3} deps  ({:.0}%)", icon, lic.cyan(), deps.len(), deps.len() as f64 / total_deps as f64 * 100.0);
        }
        println!();

        if suggestions.is_empty() {
            println!("  {} No redundant license groups detected", "✅".green().bold());
            println!();
            println!("  Your license landscape is already clean — {} unique license(s)", counts.len());
        } else {
            println!("  {}:", "Simplification opportunities".bold());
            for (i, s) in suggestions.iter().enumerate() {
                println!(
                    "  {} Group {} — {} unique licenses could be unified to {}:",
                    "💡".yellow(),
                    i + 1,
                    s.details.len(),
                    s.recommended.bold().green()
                );
                for lg in &s.details {
                    println!("    • {} → {}", lg.license.cyan(), lg.count);
                }
                println!("    {} deps could be simplified", s.total_deps.to_string().cyan());
                println!();
            }

            if total_reducible > 0 {
                println!("  {}:", "Summary".bold());
                println!("    {} unique license(s) could reduce to fewer", total_reducible);
                println!("    Less licenses = easier compliance management");
            }
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct SimplifySuggestion {
    equivalent_licenses: Vec<String>,
    recommended: String,
    total_deps: usize,
    details: Vec<LicenseGroup>,
}

#[derive(Serialize)]
struct LicenseGroup {
    license: String,
    count: usize,
}

/// 返回功能等价的许可证组
/// 每组中第一个是推荐统一的目标许可证
fn get_equivalent_groups() -> Vec<Vec<&'static str>> {
    vec![
        vec!["MIT", "ISC", "0BSD", "Unlicense", "CC0-1.0"],
        vec!["MIT", "BSD-2-Clause", "BSD-3-Clause"],
        vec!["Apache-2.0", "MIT", "ISC"],
        vec!["GPL-2.0", "GPL-2.0-only"],
        vec!["GPL-3.0", "GPL-3.0-only"],
        vec!["LGPL-2.1", "LGPL-2.0"],
        vec!["LGPL-3.0", "LGPL-3.0-only"],
        vec!["AGPL-3.0", "AGPL-3.0-only"],
        vec!["EPL-2.0", "EPL-1.0"],
    ]
}
