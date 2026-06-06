use crate::core::LicenseDetector;
use crate::output;
use crate::package_manager;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, package: String, license_text: bool) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let dep = project
        .dependencies
        .iter()
        .find(|d| d.name == package)
        .with_context(|| format!("Package '{}' not found in project dependencies", package))?;

    let lic = dep
        .license
        .as_ref()
        .map(|l| l.to_string())
        .unwrap_or_else(|| "UNKNOWN".to_string());

    let project_type = package_manager::detect_project_type(&path);

    // 获取许可证全文
    let license_content = if license_text {
        fetch_license_text(&dep.name, &dep.version, &dep.repository, &project_type).await
    } else {
        None
    };

    // 获取依赖追踪信息
    let dependents = find_dependents_simple(&project, &dep.name);

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct InspectOutput {
            name: String,
            version: String,
            license: String,
            license_type: String,
            is_direct: bool,
            repository: Option<String>,
            dependents: Vec<String>,
            license_text: Option<String>,
        }
        output::json(&InspectOutput {
            name: dep.name.clone(),
            version: dep.version.clone(),
            license: lic.clone(),
            license_type: dep.license.as_ref().map(|l| {
                if l.is_copyleft() { "copyleft" } else { "permissive" }
            }).unwrap_or("unknown").to_string(),
            is_direct: dep.is_direct,
            repository: dep.repository.clone(),
            dependents,
            license_text: license_content,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  v{}", dep.name.bold(), dep.version);
        println!("{}", "════════════════════════════════════".bold());

        println!();
        println!("  {}: {}", "License".bold(), lic.cyan());
        println!(
            "  {}: {}",
            "Type".bold(),
            if dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false) {
                "Copyleft".red()
            } else {
                "Permissive".green()
            }
        );
        println!("  {}: {}", "Direct".bold(), if dep.is_direct { "✓" } else { "✗" });

        if let Some(ref repo) = dep.repository {
            println!("  {}: {}", "Repository".bold(), repo.dimmed());
        }

        if dependents.is_empty() && !dep.is_direct {
            println!("  {}: root project", "Pulled by".bold());
        } else if !dependents.is_empty() {
            println!("  {}:", "Pulled in by".bold());
            for parent in &dependents {
                println!("    • {}", parent);
            }
        }

        if let Some(content) = license_content {
            println!();
            println!("{}", "┌─ License Text ──────────────────────".bold());
            // 只显示前 30 行
            for (i, line) in content.lines().enumerate() {
                if i >= 30 {
                    println!("│ ... ({} more lines)", content.lines().count() - 30);
                    break;
                }
                println!("│ {}", line);
            }
            println!("{}", "└──────────────────────────────────────".dimmed());
        }
    }

    Ok(())
}

fn find_dependents_simple(project: &crate::models::ProjectInfo, target: &str) -> Vec<String> {
    let direct_names: Vec<&str> = project
        .dependencies
        .iter()
        .filter(|d| d.is_direct)
        .map(|d| d.name.as_str())
        .collect();

    let mut deps = Vec::new();
    for dep in &project.dependencies {
        if dep.name != target && direct_names.contains(&dep.name.as_str()) {
            // 简单启发：直接依赖可能引入了 target
            deps.push(dep.name.clone());
        }
    }
    deps
}

async fn fetch_license_text(
    _name: &str,
    _version: &str,
    _repository: &Option<String>,
    _project_type: &package_manager::ProjectType,
) -> Option<String> {
    // 简化为返回 None，因为完整的 LICENSE 下载逻辑在 download_cmd 中
    // 这里可以调用 download_cmd 的内部函数，但避免模块耦合先返回 None
    None
}
