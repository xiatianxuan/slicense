use crate::core::LicenseDetector;
use crate::package_manager;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, package: String) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 查找目标包
    let dep = match project.dependencies.iter().find(|d| d.name == package) {
        Some(d) => d,
        None => anyhow::bail!("Package '{}' not found in project dependencies", package),
    };

    let lic = dep
        .license
        .as_ref()
        .map(|l| l.to_string())
        .unwrap_or_else(|| "UNKNOWN".to_string());

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct WhyOutput {
            name: String,
            version: String,
            license: String,
            is_direct: bool,
            dependents: Vec<String>,
        }
        let dependents = find_dependents(&path, &package).await;
        output::json(&WhyOutput {
            name: dep.name.clone(),
            version: dep.version.clone(),
            license: lic,
            is_direct: dep.is_direct,
            dependents,
        });
        return Ok(());
    }

    println!(
        "{} v{} [{}]",
        dep.name.bold(),
        dep.version.green(),
        lic.cyan()
    );

    if dep.is_direct {
        println!("  {}", "→ Direct dependency (declared in manifest)".dimmed());
    } else {
        println!("  {}", "→ Transitive dependency (pulled in by another package)".dimmed());
        let dependents = find_dependents(&path, &package).await;
        if !dependents.is_empty() {
            println!("\n  {}:", "Pulled in by:".yellow());
            for parent in &dependents {
                println!("    • {}", parent);
            }
        }
    }

    Ok(())
}

async fn find_dependents(path: &std::path::Path, target: &str) -> Vec<String> {
    let project_type = package_manager::detect_project_type(path);

    // 尝试用 cargo tree 追踪
    if project_type == package_manager::ProjectType::Cargo {
        if let Ok(deps) = find_cargo_dependents(path, target) {
            if !deps.is_empty() {
                return deps;
            }
        }
    }

    // 尝试用 npm 的 package-lock.json 追踪
    if project_type == package_manager::ProjectType::Npm {
        if let Ok(deps) = find_npm_dependents(path, target) {
            if !deps.is_empty() {
                return deps;
            }
        }
    }

    // 尝试用 go mod why 追踪
    if project_type == package_manager::ProjectType::Go {
        if let Ok(deps) = find_go_dependents(path, target) {
            if !deps.is_empty() {
                return deps;
            }
        }
    }

    Vec::new()
}

fn find_cargo_dependents(path: &std::path::Path, target: &str) -> Result<Vec<String>> {
    let output = std::process::Command::new("cargo")
        .args(["tree", "-i", target, "--depth", "1"])
        .current_dir(path)
        .output()?;

    if !output.status.success() {
        return Ok(Vec::new());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut deps = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        // cargo tree 格式: "crate_name v1.0.0"
        // 跳过第一行（它自身）
        if trimmed.contains(target) && !trimmed.starts_with(target) {
            // 提取 crate 名称（在第一个空格前）
            if let Some(name) = trimmed.split(' ').next() {
                if name != target {
                    deps.push(name.to_string());
                }
            }
        }
    }

    Ok(deps)
}

fn find_npm_dependents(path: &std::path::Path, target: &str) -> Result<Vec<String>> {
    let lock_path = path.join("package-lock.json");
    if !lock_path.exists() {
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(&lock_path)?;
    let lock: serde_json::Value = serde_json::from_str(&content)?;

    let mut dependents = Vec::new();

    if let Some(packages_obj) = lock.get("packages") {
        if let Some(packages) = packages_obj.as_object() {
            for (pkg_path, pkg_data) in packages {
                if let Some(reqs_obj) = pkg_data.get("requires") {
                    if let Some(reqs) = reqs_obj.as_object() {
                        if reqs.contains_key(target) {
                            // 提取包名（去掉 node_modules/ 前缀和路径）
                            let name = pkg_path
                                .rsplit('/')
                                .next()
                                .unwrap_or(pkg_path)
                                .to_string();
                            if !dependents.contains(&name) {
                                dependents.push(name);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(dependents)
}

fn find_go_dependents(path: &std::path::Path, target: &str) -> Result<Vec<String>> {
    let output = std::process::Command::new("go")
        .args(["mod", "why", "-m", target])
        .current_dir(path)
        .output()?;

    if !output.status.success() {
        return Ok(Vec::new());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut deps = Vec::new();
    let mut saw_target = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == target {
            saw_target = true;
            continue;
        }
        if saw_target && !trimmed.starts_with('(') {
            deps.push(trimmed.to_string());
        }
    }

    Ok(deps)
}
