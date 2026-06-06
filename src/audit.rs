use crate::models::ProjectInfo;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditSnapshot {
    timestamp: String,
    project_name: String,
    project_version: String,
    dependencies: HashMap<String, String>, // name -> license
    #[serde(default)]
    versions: HashMap<String, String>, // name -> version
}

pub struct LicenseAuditor;

impl LicenseAuditor {
    pub fn save_snapshot(project: &ProjectInfo, path: &Path) -> Result<()> {
        let mut dependencies = HashMap::new();
        let mut versions = HashMap::new();
        for dep in &project.dependencies {
            let license = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            dependencies.insert(dep.name.clone(), license);
            versions.insert(dep.name.clone(), dep.version.clone());
        }

        let snapshot = AuditSnapshot {
            timestamp: chrono::Utc::now().to_rfc3339(),
            project_name: project.name.clone(),
            project_version: project.version.clone(),
            dependencies,
            versions,
        };

        let json = serde_json::to_string_pretty(&snapshot)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn load_snapshot(path: &Path) -> Result<AuditSnapshot> {
        let content = fs::read_to_string(path)?;
        let snapshot: AuditSnapshot = serde_json::from_str(&content)?;
        Ok(snapshot)
    }

    pub fn compare(
        old_snapshot_path: &Path,
        new_project: &ProjectInfo,
    ) -> Result<AuditReport> {
        let old = Self::load_snapshot(old_snapshot_path)?;

        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        let mut unchanged = Vec::new();

        let mut old_deps = old.dependencies.clone();
        let old_versions = old.versions.clone();

        // 检查新依赖
        for dep in &new_project.dependencies {
            let new_license = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            let new_ver = dep.version.clone();

            if let Some(old_license) = old_deps.remove(&dep.name) {
                let old_ver = old_versions.get(&dep.name).cloned();
                if old_license != new_license || old_ver.as_deref() != Some(&new_ver) {
                    changed.push(ChangeEntry {
                        name: dep.name.clone(),
                        old_license,
                        new_license,
                        old_version: old_ver,
                        new_version: Some(new_ver),
                    });
                } else {
                    unchanged.push(dep.name.clone());
                }
            } else {
                added.push(ChangeEntry {
                    name: dep.name.clone(),
                    old_license: "N/A".to_string(),
                    new_license,
                    old_version: None,
                    new_version: Some(new_ver),
                });
            }
        }

        // 剩余的是被移除的依赖
        for (name, license) in old_deps {
            let old_ver = old_versions.get(&name).cloned();
            removed.push(ChangeEntry {
                name,
                old_license: license,
                new_license: "N/A".to_string(),
                old_version: old_ver,
                new_version: None,
            });
        }

        let has_changes = !added.is_empty() || !removed.is_empty() || !changed.is_empty();

        Ok(AuditReport {
            old_timestamp: old.timestamp,
            new_timestamp: chrono::Utc::now().to_rfc3339(),
            added,
            removed,
            changed,
            unchanged,
            has_changes,
        })
    }

    pub fn compare_snapshots(old_path: &Path, new_path: &Path) -> Result<AuditReport> {
        let old = Self::load_snapshot(old_path)?;
        let new = Self::load_snapshot(new_path)?;

        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        let mut unchanged = Vec::new();

        let mut new_deps = new.dependencies.clone();
        let new_versions = new.versions.clone();

        for (name, old_license) in &old.dependencies {
            let old_ver = old.versions.get(name).cloned();
            if let Some(new_license) = new_deps.remove(name) {
                let new_ver = new_versions.get(name).cloned();
                if old_license != &new_license || old_ver != new_ver {
                    changed.push(ChangeEntry {
                        name: name.clone(),
                        old_license: old_license.clone(),
                        new_license,
                        old_version: old_ver,
                        new_version: new_ver,
                    });
                } else {
                    unchanged.push(name.clone());
                }
            } else {
                removed.push(ChangeEntry {
                    name: name.clone(),
                    old_license: old_license.clone(),
                    new_license: "N/A".to_string(),
                    old_version: old_ver,
                    new_version: None,
                });
            }
        }

        for (name, new_license) in new_deps {
            let new_ver = new_versions.get(&name).cloned();
            added.push(ChangeEntry {
                name,
                old_license: "N/A".to_string(),
                new_license,
                old_version: None,
                new_version: new_ver,
            });
        }

        let has_changes = !added.is_empty() || !removed.is_empty() || !changed.is_empty();

        Ok(AuditReport {
            old_timestamp: old.timestamp,
            new_timestamp: new.timestamp,
            added,
            removed,
            changed,
            unchanged,
            has_changes,
        })
    }

    pub fn print_report(report: &AuditReport) {
        use colored::Colorize;

        println!("{}", "=== License Audit Report ===".bold().green());
        println!("Old snapshot: {}", report.old_timestamp);
        println!("New scan: {}\n", report.new_timestamp);

        if !report.has_changes {
            println!("{}", "✓ No license changes detected".green().bold());
            return;
        }

        if !report.added.is_empty() {
            println!("{}", "Added Dependencies:".green().bold());
            for entry in &report.added {
                let ver = entry.new_version.as_deref().unwrap_or("?");
                println!("  + {} v{} [{}]", entry.name.green(), ver, entry.new_license);
            }
            println!();
        }

        if !report.removed.is_empty() {
            println!("{}", "Removed Dependencies:".red().bold());
            for entry in &report.removed {
                let ver = entry.old_version.as_deref().unwrap_or("?");
                println!("  - {} v{} [{}]", entry.name.red(), ver, entry.old_license);
            }
            println!();
        }

        if !report.changed.is_empty() {
            println!("{}", "Changed Dependencies:".yellow().bold());
            for entry in &report.changed {
                let old_ver = entry.old_version.as_deref().unwrap_or("?");
                let new_ver = entry.new_version.as_deref().unwrap_or("?");
                if entry.old_license != entry.new_license {
                    println!(
                        "  ~ {} v{}→v{} [{} → {}]",
                        entry.name.yellow(),
                        old_ver,
                        new_ver,
                        entry.old_license,
                        entry.new_license
                    );
                } else {
                    println!(
                        "  ~ {} v{} → v{} [{}]",
                        entry.name.yellow(),
                        old_ver,
                        new_ver,
                        entry.new_license
                    );
                }
            }
            println!();
        }

        println!("Unchanged: {} dependencies", report.unchanged.len());
    }
}

#[derive(Debug)]
pub struct AuditReport {
    pub old_timestamp: String,
    pub new_timestamp: String,
    pub added: Vec<ChangeEntry>,
    pub removed: Vec<ChangeEntry>,
    pub changed: Vec<ChangeEntry>,
    pub unchanged: Vec<String>,
    pub has_changes: bool,
}

#[derive(Debug)]
pub struct ChangeEntry {
    pub name: String,
    pub old_license: String,
    pub new_license: String,
    pub old_version: Option<String>,
    pub new_version: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Dependency, LicenseType};
    use tempfile::NamedTempFile;

    fn create_test_project() -> ProjectInfo {
        ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "serde".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        }
    }

    #[test]
    fn test_save_and_load_snapshot() {
        let temp_file = NamedTempFile::new().unwrap();
        let project = create_test_project();

        LicenseAuditor::save_snapshot(&project, temp_file.path()).unwrap();
        let snapshot = LicenseAuditor::load_snapshot(temp_file.path()).unwrap();

        assert_eq!(snapshot.project_name, "test");
        assert!(snapshot.dependencies.contains_key("serde"));
    }

    #[test]
    fn test_compare_no_changes() {
        let temp_file = NamedTempFile::new().unwrap();
        let project = create_test_project();

        LicenseAuditor::save_snapshot(&project, temp_file.path()).unwrap();
        let report = LicenseAuditor::compare(temp_file.path(), &project).unwrap();

        assert!(!report.has_changes);
        assert_eq!(report.added.len(), 0);
        assert_eq!(report.removed.len(), 0);
        assert_eq!(report.changed.len(), 0);
    }

    #[test]
    fn test_compare_with_changes() {
        let temp_file = NamedTempFile::new().unwrap();
        let old_project = create_test_project();

        LicenseAuditor::save_snapshot(&old_project, temp_file.path()).unwrap();

        let mut new_project = create_test_project();
        new_project.dependencies.push(Dependency {
            name: "tokio".to_string(),
            version: "1.0.0".to_string(),
            license: Some(LicenseType::Mit),
            spdx_expression: None,
            repository: None,
            description: None,
            is_direct: true,
        });

        let report = LicenseAuditor::compare(temp_file.path(), &new_project).unwrap();

        assert!(report.has_changes);
        assert_eq!(report.added.len(), 1);
        assert_eq!(report.added[0].name, "tokio");
    }
}