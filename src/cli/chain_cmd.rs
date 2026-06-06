use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, show_all: bool) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 构建依赖关系：name -> (version, license, direct?)
    let _dep_map: std::collections::HashMap<String, (String, Option<String>, bool)> = project
        .dependencies
        .iter()
        .map(|d| {
            let lic = d.license.as_ref().map(|l| l.to_string());
            (d.name.clone(), (d.version.clone(), lic, d.is_direct))
        })
        .collect();

    // 找出所有 copyleft / unknown 依赖
    let problem_deps: Vec<_> = project.dependencies.iter().filter(|d| {
        let is_copyleft = d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false);
        let is_unknown = d.license.is_none();
        is_copyleft || (is_unknown && show_all)
    }).collect();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ChainOutput {
            total_deps: usize,
            problem_deps: usize,
            chains: Vec<Chain>,
        }
        #[derive(Serialize)]
        struct Chain {
            package: String,
            version: String,
            license: String,
            is_direct: bool,
            chain_depth: usize,
        }
        output::json(&ChainOutput {
            total_deps: project.dependencies.len(),
            problem_deps: problem_deps.len(),
            chains: problem_deps.iter().map(|d| Chain {
                package: d.name.clone(),
                version: d.version.clone(),
                license: d.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
                is_direct: d.is_direct,
                chain_depth: 1,
            }).collect(),
        });
    } else {
        println!("{}", "══════════════════════════════════════════════".bold());
        println!(
            "  {}  Copyleft/Unknown Dependency Chains",
            "⛓".bold()
        );
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();

        if problem_deps.is_empty() {
            println!("  {} No copyleft or unknown dependencies found!", "✅".green().bold());
            println!();
            println!("  {} All {} dependencies use permissive licenses", "✓".green(), project.dependencies.len());
        } else {
            println!("  {} {} copyleft/unknown dep(s) in {} total:\n",
                "⚠".yellow().bold(),
                problem_deps.len(),
                project.dependencies.len()
            );

            for dep in &problem_deps {
                let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
                let is_cp = dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false);
                let icon = if is_cp { "⛓".red() } else { "?".yellow() };
                let tag = if dep.is_direct { "direct" } else { "transitive" };

                println!("  {} {:30}  v{}  [{}]", icon, dep.name.bold(), dep.version.cyan(), lic.red());
                println!("    └─ {} {}", tag.dimmed(), "(review impact on your project)".dimmed());

                if is_cp {
                    println!("    └─ {}", get_copyleft_impact(&lic).yellow());
                }
                println!();
            }

            // 汇总
            let direct_cp = problem_deps.iter().filter(|d| d.is_direct).count();
            let transitive_cp = problem_deps.len() - direct_cp;
            println!("  {}:", "Summary".bold());
            println!("    Direct copyleft:    {}", direct_cp);
            println!("    Transitive copyleft: {}", transitive_cp);

            if direct_cp > 0 {
                println!();
                println!("  {} {} direct copyleft deps — your project may need to be copyleft-licensed",
                    "⚠".yellow(), direct_cp);
            }
        }
    }

    Ok(())
}

fn get_copyleft_impact(lic: &str) -> &'static str {
    match lic {
        "AGPL-3.0" | "AGPL3" => "Network use triggers source code disclosure — even SaaS",
        "GPL-3.0" | "GPL3" => "Distribution requires full source code under GPL-3.0",
        "GPL-2.0" | "GPL2" => "Distribution requires full source code under GPL-2.0",
        "LGPL-3.0" | "LGPL3" | "LGPL-2.1" | "LGPL2" => "Modifications to THIS library must be LGPL",
        "MPL-2.0" | "MPL2" => "Modified MPL files must remain MPL-2.0",
        _ => "Review the license terms for specific requirements",
    }
}
