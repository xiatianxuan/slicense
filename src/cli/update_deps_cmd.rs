use crate::core::LicenseDetector;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;
use std::process::Command;

pub async fn run(path: PathBuf, dry_run: bool) -> Result<()> {
    // 检测更新前的状态
    let before = detect_snapshot(&path).await?;

    // 根据生态系统运行 update
    let manifests = detect_ecosystem(&path);
    if manifests.is_empty() {
        anyhow::bail!("No supported manifests found in {}", path.display());
    }

    println!("{}", "════════════════════════════════════".bold());
    println!("  {}  Update Dependencies", "🔄".bold());
    println!("{}", "════════════════════════════════════".bold());
    println!();

    if dry_run {
        println!("  {} Dry run — no packages will be updated", "Note:".dimmed());
        println!();
    }

    for (eco, manifest) in &manifests {
        println!("  {} {} ({})", "⟳".dimmed(), eco.bold(), manifest.display());
        if !dry_run {
            run_update_command(eco, &path);
        }
    }

    // 检测更新后的状态
    let after = detect_snapshot(&path).await?;

    // 对比
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed: Vec<(String, String, String, String, String)> = Vec::new();

    let map_before: std::collections::HashMap<_, _> = before.iter().map(|d| (&d.name, d)).collect();
    let map_after: std::collections::HashMap<_, _> = after.iter().map(|d| (&d.name, d)).collect();

    for (name, dep) in &map_after {
        if !map_before.contains_key(name) {
            added.push(((*name).clone(), dep.license_str(), dep.version.clone()));
        } else if let Some(old) = map_before.get(name) {
            if old.version != dep.version || old.license_str() != dep.license_str() {
                changed.push(((*name).clone(), old.license_str(), dep.license_str(), old.version.clone(), dep.version.clone()));
            }
        }
    }
    for (name, dep) in &map_before {
        if !map_after.contains_key(name) {
            removed.push(((*name).clone(), dep.license_str(), dep.version.clone()));
        }
    }

    println!();
    if added.is_empty() && removed.is_empty() && changed.is_empty() {
        println!("  {} No changes detected", "✓".green());
    } else {
        println!("  {}:", "Changes".bold());
        for (name, lic, ver) in &added {
            println!("    {} {} v{} [{}]", "+".green(), name.bold(), ver.dimmed(), lic);
        }
        for (name, lic, ver) in &removed {
            println!("    {} {} v{} [{}]", "-".red(), name.bold(), ver.dimmed(), lic);
        }
        for (name, old_lic, new_lic, old_ver, new_ver) in &changed {
            let lic_change = if old_lic != new_lic { format!(" {} → {}", old_lic.red(), new_lic.green()) } else { String::new() };
            println!("    {} {} {} → {}{}", "~".yellow(), name.bold(), old_ver.dimmed(), new_ver.cyan(), lic_change);
        }
    }

    println!();
    println!("  Summary: {} added, {} removed, {} changed", added.len(), removed.len(), changed.len());

    Ok(())
}

struct DepSnapshot {
    name: String,
    version: String,
    license: Option<String>,
}

impl DepSnapshot {
    fn license_str(&self) -> String {
        self.license.clone().unwrap_or_else(|| "UNKNOWN".to_string())
    }
}

async fn detect_snapshot(path: &PathBuf) -> Result<Vec<DepSnapshot>> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(path).await?;
    Ok(project.dependencies.iter().map(|d| DepSnapshot {
        name: d.name.clone(),
        version: d.version.clone(),
        license: d.license.as_ref().map(|l| l.to_string()),
    }).collect())
}

fn detect_ecosystem(path: &PathBuf) -> Vec<(&'static str, PathBuf)> {
    let mut manifests = Vec::new();
    if path.join("Cargo.toml").exists() { manifests.push(("cargo", path.join("Cargo.toml"))); }
    if path.join("package.json").exists() { manifests.push(("npm", path.join("package.json"))); }
    if path.join("requirements.txt").exists() || path.join("pyproject.toml").exists() {
        manifests.push(("pip", path.join("requirements.txt")));
    }
    if path.join("go.mod").exists() { manifests.push(("go", path.join("go.mod"))); }
    if path.join("pom.xml").exists() { manifests.push(("maven", path.join("pom.xml"))); }
    manifests
}

fn run_update_command(eco: &str, path: &PathBuf) {
    let (cmd, args) = match eco {
        "cargo" => ("cargo", vec!["update"]),
        "npm" => ("npm", vec!["update"]),
        "pip" => ("pip", vec!["install", "--upgrade", "-r", "requirements.txt"]),
        "go" => ("go", vec!["get", "-u", "./..."]),
        "maven" => ("mvn", vec!["versions:use-latest-releases"]),
        _ => return,
    };

    let _ = Command::new(cmd)
        .args(&args)
        .current_dir(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}
