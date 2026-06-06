use crate::core::LicenseDetector;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let lock_path = path.join(".slicense.lock");

    let mut entries = Vec::new();
    for dep in &project.dependencies {
        entries.push(LockEntry {
            name: dep.name.clone(),
            version: dep.version.clone(),
            license: dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string()),
            spdx: dep
                .spdx_expression
                .as_ref()
                .map(|e| e.to_string()),
            is_direct: dep.is_direct,
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));

    let lock_data = Lockfile {
        version: 1,
        timestamp: chrono::Utc::now().to_rfc3339(),
        project_name: project.name.clone(),
        project_version: project.version.clone(),
        project_license: project.license.as_ref().map(|l| l.to_string()),
        dependencies: entries,
    };

    let content = toml::to_string_pretty(&lock_data)?;
    std::fs::write(&lock_path, &content)?;

    println!(
        "{} {}",
        "✓ Created".green().bold(),
        lock_path.display()
    );
    println!("  {} dependencies locked", lock_data.dependencies.len());

    Ok(())
}

#[derive(serde::Serialize)]
struct Lockfile {
    version: u32,
    timestamp: String,
    project_name: String,
    project_version: String,
    project_license: Option<String>,
    dependencies: Vec<LockEntry>,
}

#[derive(serde::Serialize)]
struct LockEntry {
    name: String,
    version: String,
    license: String,
    spdx: Option<String>,
    is_direct: bool,
}
