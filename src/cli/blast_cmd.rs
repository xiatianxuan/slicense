use crate::core::LicenseDetector;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, license: String, package: Option<String>) -> Result<()> {
    let lt = LicenseType::from_str(&license);

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;
    let total = project.dependencies.len();

    // 评估影响
    let mut impacts = Vec::new();

    // 检查是否与现有 copyleft 冲突
    let existing_copyleft: Vec<_> = project.dependencies.iter()
        .filter(|d| d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false))
        .collect();

    if lt.is_permissive() && !existing_copyleft.is_empty() {
        impacts.push(Impact {
            category: "Compatibility".to_string(),
            severity: "high".to_string(),
            text: format!(
                "{} permissive license is compatible with {} existing copyleft deps — OK",
                lt, existing_copyleft.len()
            ),
        });
    }

    if lt.is_copyleft() {
        if matches!(lt, LicenseType::Agpl3) {
            impacts.push(Impact {
                category: "Network use".to_string(),
                severity: "critical".to_string(),
                text: "AGPL-3.0 requires source disclosure even for network/SaaS use. Your deployment model may need to change.".to_string(),
            });
            impacts.push(Impact {
                category: "Commercial".to_string(),
                severity: "high".to_string(),
                text: "Your entire project may need to be released under AGPL-3.0 if you distribute binaries.".to_string(),
            });
        } else if matches!(lt, LicenseType::Gpl3 | LicenseType::Gpl2) {
            impacts.push(Impact {
                category: "Source code".to_string(),
                severity: "high".to_string(),
                text: format!("{} requires your project to be released under the same license if distributed", lt),
            });
            impacts.push(Impact {
                category: "Commercial".to_string(),
                severity: "medium".to_string(),
                text: "Distribution of binaries requires full source code disclosure".to_string(),
            });
        } else if matches!(lt, LicenseType::Lgpl2 | LicenseType::Lgpl3) {
            impacts.push(Impact {
                category: "Library only".to_string(),
                severity: "low".to_string(),
                text: "LGPL only affects the library itself — your code can use any license".to_string(),
            });
            impacts.push(Impact {
                category: "Modification".to_string(),
                severity: "medium".to_string(),
                text: "Any modifications to THIS library must remain LGPL".to_string(),
            });
        } else if matches!(lt, LicenseType::Mpl2) {
            impacts.push(Impact {
                category: "File-level".to_string(),
                severity: "low".to_string(),
                text: "MPL-2.0 is file-level copyleft — only modified MPL files must stay MPL".to_string(),
            });
        }
    }

    // 检查许可证多样性影响
    let unique_before = {
        let mut set = std::collections::HashSet::new();
        for d in &project.dependencies {
            if let Some(ref l) = d.license {
                set.insert(l.to_string());
            }
        }
        set.len()
    };

    let already_has = project.dependencies.iter()
        .any(|d| d.license.as_ref().map(|l| *l == lt).unwrap_or(false));

    if !already_has {
        impacts.push(Impact {
            category: "Diversity".to_string(),
            severity: "low".to_string(),
            text: format!("Adds a new license type ({} → {}) — increases compliance complexity", unique_before, unique_before + 1),
        });
    }

    // 检查是否是 AGPL 的最坏情况
    if matches!(lt, LicenseType::Agpl3) {
        impacts.push(Impact {
            category: "Supply chain".to_string(),
            severity: "critical".to_string(),
            text: "All transitive dependencies of this package must also be AGPL-compatible".to_string(),
        });
    }

    // 影响等级
    let max_severity = impacts.iter().map(|i| severity_rank(&i.severity)).max().unwrap_or(0);

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct BlastOutput {
            proposed_license: String,
            package: Option<String>,
            total_deps: usize,
            max_impact: String,
            impacts: Vec<Impact>,
        }
        output::json(&BlastOutput {
            proposed_license: lt.to_string(),
            package,
            total_deps: total,
            max_impact: match max_severity {
                3 => "critical",
                2 => "high",
                1 => "medium",
                _ => "low",
            }.to_string(),
            impacts,
        });
    } else {
        let (icon, label) = match max_severity {
            3 => ("🔴".red(), "CRITICAL"),
            2 => ("🟡".yellow(), "HIGH"),
            1 => ("🟠".yellow(), "MEDIUM"),
            _ => ("🟢".green(), "LOW"),
        };

        println!("{}", "══════════════════════════════════════════════".bold());
        println!(
            "  {}  Blast Radius: {}",
            "💥".bold(),
            lt.to_string().bold().cyan()
        );
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();

        if let Some(ref pkg) = package {
            println!("  {}  Adding **{}** (licensed as {})", "📦".bold(), pkg.bold(), lt.to_string().cyan());
        } else {
            println!("  {}  Adding a dependency with license: {}", "📦".bold(), lt.to_string().cyan());
        }
        println!();
        println!("  {}  {} — Overall impact: {}", icon, label.bold(), get_impact_summary(&lt));
        println!();

        println!("  {}:", "Impacts".bold());
        for imp in &impacts {
            let sev_icon = match imp.severity.as_str() {
                "critical" => "🔴".red(),
                "high" => "🟡".yellow(),
                "medium" => "🟠".yellow(),
                _ => "🟢".green(),
            };
            println!("    {} [{}] {}", sev_icon, imp.category.dimmed(), imp.text);
        }

        if !impacts.is_empty() {
            println!();
            println!("  {}:", "Mitigations".bold());
            if lt.is_copyleft() {
                println!("    • Use LGPL-2.1/LGPL-3.0 version instead (weaker copyleft)");
                println!("    • Isolate this dependency in a separate process/service");
                println!("    • Use a dynamically-linked version if available");
            } else {
                println!("    ✅ No special mitigations needed for this license");
            }
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct Impact {
    category: String,
    severity: String,
    text: String,
}

fn severity_rank(s: &str) -> u32 {
    match s {
        "critical" => 3,
        "high" => 2,
        "medium" => 1,
        _ => 0,
    }
}

fn get_impact_summary(lt: &LicenseType) -> &'static str {
    match lt {
        LicenseType::Agpl3 => "Network copyleft — affects even SaaS deployments",
        LicenseType::Gpl3 | LicenseType::Gpl2 => "Strong copyleft — must open-source your project",
        LicenseType::Lgpl2 | LicenseType::Lgpl3 => "Weak copyleft — only the library itself is affected",
        LicenseType::Mpl2 => "File-level copyleft — only modified MPL files are affected",
        LicenseType::Mit | LicenseType::Isc | LicenseType::Bsd2 | LicenseType::Bsd3 => "Permissive — no significant impact",
        LicenseType::Unlicense | LicenseType::Cc0 => "Public domain — zero impact",
        _ => "Custom — review the terms carefully",
    }
}
