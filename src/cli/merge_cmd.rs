use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use walkdir::WalkDir;

pub async fn run(path: PathBuf) -> Result<()> {
    // 查找所有子项目
    let sub_projects = find_sub_projects(&path)?;

    if sub_projects.is_empty() {
        anyhow::bail!("No sub-projects found in {}", path.display());
    }

    let total = sub_projects.len();
    let mut merged_deps: HashMap<String, MergedDep> = HashMap::new();
    let mut sub_project_licenses: Vec<SubProjectInfo> = Vec::new();

    for (i, sub_path) in sub_projects.iter().enumerate() {
        let rel = sub_path.strip_prefix(&path).unwrap_or(sub_path);
        print!(
            "  {} [{}/{}] {} ... ",
            "⟳".dimmed(),
            i + 1,
            total,
            rel.display()
        );

        match LicenseDetector::new() {
            Ok(mut detector) => match detector.detect(sub_path).await {
                Ok(project) => {
                    println!("{}", "✓".green());
                    sub_project_licenses.push(SubProjectInfo {
                        name: project.name.clone(),
                        version: project.version.clone(),
                        license: project.license.as_ref().map(|l| l.to_string()),
                        path: rel.display().to_string(),
                        dep_count: project.dependencies.len(),
                    });
                    for dep in project.dependencies {
                        let entry = merged_deps.entry(dep.name.clone()).or_insert(MergedDep {
                            name: dep.name.clone(),
                            versions: Vec::new(),
                            licenses: Vec::new(),
                            is_direct_anywhere: false,
                            found_in: Vec::new(),
                        });
                        if !entry.versions.contains(&dep.version) {
                            entry.versions.push(dep.version.clone());
                        }
                        let lic = dep.license.as_ref().map(|l| l.to_string());
                        if let Some(l) = lic {
                            if !entry.licenses.contains(&l) {
                                entry.licenses.push(l);
                            }
                        }
                        if dep.is_direct {
                            entry.is_direct_anywhere = true;
                        }
                        let sub_name = project.name.clone();
                        if !entry.found_in.contains(&sub_name) {
                            entry.found_in.push(sub_name);
                        }
                    }
                }
                Err(e) => {
                    println!("{} {}", "✗".red(), e);
                }
            },
            Err(e) => {
                println!("{} {}", "✗".red(), e);
            }
        }
    }

    let mut sorted_deps: Vec<_> = merged_deps.into_values().collect();
    sorted_deps.sort_by(|a, b| a.name.cmp(&b.name));
    let unique_total = sorted_deps.len();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct MergeOutput {
            sub_projects: Vec<SubProjectInfo>,
            dependencies: Vec<MergedDep>,
            total_projects: usize,
            total_unique_deps: usize,
        }
        output::json(&MergeOutput {
            sub_projects: sub_project_licenses,
            dependencies: sorted_deps,
            total_projects: total,
            total_unique_deps: unique_total,
        });
    } else {
        println!();
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  {} sub-projects, {} unique deps", "Merge Report".bold(), total, sorted_deps.len());
        println!("{}", "════════════════════════════════════".bold());

        println!();
        println!("{}", "Sub-projects:".bold());
        for sp in &sub_project_licenses {
            println!(
                "  {} v{} [{}] — {} deps  ({})",
                sp.name.bold(),
                sp.version.cyan(),
                sp.license.as_deref().unwrap_or("N/A"),
                sp.dep_count,
                sp.path.dimmed()
            );
        }

        println!();
        println!("{}", "Dependencies (merged):".bold());
        for dep in &sorted_deps {
            let lics = dep.licenses.join(", ");
            let _found_in = dep.found_in.join(", ");
            let dt = if dep.is_direct_anywhere { "direct" } else { "transitive" };
            println!(
                "  {} {:25} {:12} [{}]",
                if dep.licenses.iter().any(|l| is_copyleft_str(l)) { "⚠".red() } else { "·".green() },
                dep.name.bold(),
                lics.cyan(),
                dt.dimmed(),
            );
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct SubProjectInfo {
    name: String,
    version: String,
    license: Option<String>,
    path: String,
    dep_count: usize,
}

#[derive(Serialize)]
struct MergedDep {
    name: String,
    versions: Vec<String>,
    licenses: Vec<String>,
    is_direct_anywhere: bool,
    found_in: Vec<String>,
}

fn is_copyleft_str(lic: &str) -> bool {
    let u = lic.to_uppercase();
    u.contains("GPL") || u.contains("AGPL") || u.contains("LGPL") || u.contains("MPL") || u.contains("OSL")
}

fn find_sub_projects(root: &std::path::Path) -> Result<Vec<PathBuf>> {
    let mut projects = Vec::new();

    for entry in WalkDir::new(root)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.starts_with('.') && name != "node_modules" && name != "target"
                && name != "vendor" && name != ".git"
        })
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }

        let is_manifest = matches!(
            entry.file_name().to_string_lossy().as_ref(),
            "Cargo.toml" | "package.json" | "go.mod" | "pyproject.toml" | "pom.xml"
                | "build.gradle" | "Gemfile" | "pubspec.yaml"
        );

        if is_manifest {
            if let Some(parent) = entry.path().parent() {
                if !projects.contains(&parent.to_path_buf()) {
                    projects.push(parent.to_path_buf());
                }
            }
        }
    }

    projects.sort();
    Ok(projects)
}
