use crate::core::LicenseDetector;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::SnapAction;

pub fn run(path: PathBuf, action: SnapAction) -> Result<()> {
    match action {
        SnapAction::Create { output } => run_create(path, output),
        SnapAction::Diff { from, to } => run_diff(path, from, to),
        SnapAction::List => run_list(path),
        SnapAction::Export { snap, output } => run_export(path, snap, output),
    }
}

fn get_snap_dir(path: &PathBuf) -> PathBuf {
    path.join(".slicense-snapshots")
}

fn run_create(path: PathBuf, name: Option<String>) -> Result<()> {
    let snap_name = name.unwrap_or_else(|| {
        chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string()
    });

    let rt = tokio::runtime::Runtime::new()?;
    let project = rt.block_on(async {
        let mut detector = LicenseDetector::new()?;
        detector.detect(&path).await
    })?;

    let snap = Snapshot {
        name: snap_name.clone(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        project_name: project.name.clone(),
        project_license: project.license.as_ref().map(|l| l.to_string()),
        dependencies: project.dependencies.iter().map(|d| SnapDep {
            name: d.name.clone(),
            version: d.version.clone(),
            license: d.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
        }).collect(),
    };

    let dir = get_snap_dir(&path);
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.json", snap_name));
    std::fs::write(&file, serde_json::to_string_pretty(&snap)?)?;

    println!("  {} Snapshot '{}' created ({} deps)", "✓".green().bold(), snap_name.bold(), snap.dependencies.len());
    Ok(())
}

fn run_diff(path: PathBuf, from: String, to: String) -> Result<()> {
    let dir = get_snap_dir(&path);
    let snap1 = load_snap(&dir, &from)?;
    let snap2 = load_snap(&dir, &to)?;

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    let map1: std::collections::HashMap<_, _> = snap1.dependencies.iter().map(|d| (&d.name, d)).collect();
    let map2: std::collections::HashMap<_, _> = snap2.dependencies.iter().map(|d| (&d.name, d)).collect();

    for (name, dep) in &map2 {
        if !map1.contains_key(name) {
            added.push((*name).clone());
        } else if let Some(old) = map1.get(name) {
            if old.license != dep.license {
                changed.push(((*name).clone(), old.license.clone(), dep.license.clone()));
            }
        }
    }
    for name in map1.keys() {
        if !map2.contains_key(name) {
            removed.push((*name).clone());
        }
    }

    println!("  {}  {} → {}", "Diff:".bold(), from.cyan(), to.cyan());
    if added.is_empty() && removed.is_empty() && changed.is_empty() {
        println!("  No changes");
    } else {
        for a in &added { println!("    {} {}", "+".green(), a); }
        for r in &removed { println!("    {} {}", "-".red(), r); }
        for (name, old, new) in &changed {
            println!("    {} {}  {} → {}", "~".yellow(), name, old.dimmed(), new.green());
        }
    }
    Ok(())
}

fn run_list(path: PathBuf) -> Result<()> {
    let dir = get_snap_dir(&path);
    if !dir.exists() {
        println!("  No snapshots found. Create one with `slicense snapshot create`");
        return Ok(());
    }

    let mut snaps: Vec<String> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|ext| ext == "json").unwrap_or(false))
        .map(|e| e.path().file_stem().unwrap().to_string_lossy().to_string())
        .collect();
    snaps.sort();

    println!("  {} Snapshots:", "📸".bold());
    for s in &snaps {
        println!("    • {}", s.cyan());
    }
    Ok(())
}

fn run_export(path: PathBuf, snap_name: String, output: PathBuf) -> Result<()> {
    let dir = get_snap_dir(&path);
    let snap = load_snap(&dir, &snap_name)?;
    let json = serde_json::to_string_pretty(&snap)?;
    std::fs::write(&output, &json)?;
    println!("  {} Exported to {}", "✓".green().bold(), output.display());
    Ok(())
}

fn load_snap(dir: &PathBuf, name: &str) -> Result<Snapshot> {
    let file = dir.join(format!("{}.json", name));
    let content = std::fs::read_to_string(&file)
        .context(format!("Snapshot '{}' not found", name))?;
    Ok(serde_json::from_str(&content)?)
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    name: String,
    timestamp: String,
    project_name: String,
    project_license: Option<String>,
    dependencies: Vec<SnapDep>,
}

#[derive(Serialize, Deserialize)]
struct SnapDep {
    name: String,
    version: String,
    license: String,
}
