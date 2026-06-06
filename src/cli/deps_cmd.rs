use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct DepsReport {
    pub project: String,
    pub version: String,
    pub license: String,
    pub direct: Vec<DepInfo>,
    pub transitive: Vec<DepInfo>,
}

#[derive(Serialize, Clone)]
pub struct DepInfo {
    pub name: String,
    pub version: String,
    pub license: String,
    pub copyleft: bool,
    pub spdx: Option<String>,
}

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let direct: Vec<DepInfo> = project.dependencies.iter()
        .filter(|d| d.is_direct)
        .map(|d| DepInfo {
            name: d.name.clone(),
            version: d.version.clone(),
            license: d.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
            copyleft: d.license.as_ref().map_or(false, |l| l.is_copyleft()),
            spdx: d.spdx_expression.as_ref().map(|e| e.to_string()),
        })
        .collect();

    let transitive: Vec<DepInfo> = project.dependencies.iter()
        .filter(|d| !d.is_direct)
        .map(|d| DepInfo {
            name: d.name.clone(),
            version: d.version.clone(),
            license: d.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
            copyleft: d.license.as_ref().map_or(false, |l| l.is_copyleft()),
            spdx: d.spdx_expression.as_ref().map(|e| e.to_string()),
        })
        .collect();

    let report = DepsReport {
        project: project.name.clone(),
        version: project.version.clone(),
        license: project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string()),
        direct: direct.clone(),
        transitive: transitive.clone(),
    };

    if output::format() == output::OutputFormat::Json {
        output::json(&report);
        return Ok(());
    }

    // 树形输出
    println!("{}", format!("{} v{}", project.name, project.version).bold());
    println!("└── License: {}", report.license.cyan());

    // 按许可证分组统计
    let mut license_groups: BTreeMap<String, Vec<&DepInfo>> = BTreeMap::new();
    for dep in direct.iter().chain(transitive.iter()) {
        license_groups.entry(dep.license.clone()).or_default().push(dep);
    }

    println!("\n{}", format!("Direct dependencies ({}):", direct.len()).bold());
    for dep in &direct {
        let lic = colorize_license(&dep.license, dep.copyleft);
        let spdx_note = dep.spdx.as_ref().map(|s| format!(" [{}]", s)).unwrap_or_default();
        println!("  ├── {} v{} {}{}", dep.name.dimmed(), dep.version, lic, spdx_note.dimmed());
    }

    if !transitive.is_empty() {
        println!("\n{}", format!("Transitive dependencies ({}):", transitive.len()).bold());
        // 只显示前 20 个，避免输出过长
        let show = transitive.len().min(20);
        for dep in &transitive[..show] {
            let lic = colorize_license(&dep.license, dep.copyleft);
            println!("  ├── {} v{} {}", dep.name.dimmed(), dep.version, lic);
        }
        if transitive.len() > 20 {
            println!("  └── ... and {} more", transitive.len() - 20);
        }
    }

    println!("\n{}", "License distribution:".bold());
    for (license, deps) in &license_groups {
        let lic = colorize_license(license, deps.iter().any(|d| d.copyleft));
        println!("  {} × {}", lic, deps.len());
    }

    Ok(())
}

fn colorize_license(license: &str, copyleft: bool) -> colored::ColoredString {
    if license == "UNKNOWN" {
        license.red()
    } else if copyleft {
        license.yellow()
    } else {
        license.green()
    }
}
