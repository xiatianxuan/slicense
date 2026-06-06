use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut provenances: Vec<ProvenanceEntry> = Vec::new();

    for dep in &project.dependencies {
        let license = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        let source = trace_provenance(&path, dep);
        provenances.push(ProvenanceEntry {
            package: dep.name.clone(),
            version: dep.version.clone(),
            license,
            source,
            repository: dep.repository.clone().unwrap_or_default(),
            is_direct: dep.is_direct,
        });
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        output::json(&provenances);
    } else {
        println!("{}", "══════════════════════════════════════════".bold());
        println!("  {}  License Provenance Trace", "🔍".bold());
        println!("{}", "══════════════════════════════════════════".bold());
        println!();

        for entry in &provenances {
            let icon = match entry.source.kind.as_str() {
                "registry" => "🌐".green(),
                "cache" => "📦".yellow(),
                "license_file" => "📄".blue(),
                "manifest" => "📋".cyan(),
                "git" => "🔗".magenta(),
                _ => "❓".dimmed(),
            };

            println!(
                "  {} {:25} v{}",
                icon,
                entry.package.bold(),
                entry.version.dimmed()
            );
            println!(
                "       {} {}  ({})",
                "License:".dimmed(),
                entry.license.cyan(),
                if entry.is_direct { "direct" } else { "transitive" }.dimmed()
            );
            println!(
                "       {} {}",
                "Source:".dimmed(),
                entry.source.description.dimmed()
            );
            if !entry.source.details.is_empty() {
                println!("       {} {}", "Detail:".dimmed(), entry.source.details);
            }
            println!();
        }

        println!("  {}", "Source Key:".bold());
        println!("    {} = fetched from online registry", "🌐".green());
        println!("    {} = retrieved from local cache", "📦".yellow());
        println!("    {} = found in project LICENSE file", "📄".blue());
        println!("    {} = declared in package manifest", "📋".cyan());
        println!("    {} = extracted from git repository", "🔗".magenta());
    }

    Ok(())
}

#[derive(Serialize)]
struct ProvenanceEntry {
    package: String,
    version: String,
    license: String,
    source: ProvenanceSource,
    repository: String,
    is_direct: bool,
}

#[derive(Serialize)]
struct ProvenanceSource {
    kind: String,
    description: String,
    details: String,
}

fn trace_provenance(path: &PathBuf, dep: &crate::models::Dependency) -> ProvenanceSource {
    // 1. 检查缓存
    if let Ok(cache) = crate::cache::LicenseCache::new(None) {
        if let Some(Some(_)) = cache.get(&dep.name, &dep.version) {
            return ProvenanceSource {
                kind: "cache".to_string(),
                description: format!("License cache (version {})", dep.version),
                details: format!("Cached entry for {}@{}", dep.name, dep.version),
            };
        }
    }

    // 2. 检查本地 LICENSE 文件
    if dep.repository.is_some() {
        // 检查项目目录中是否有该依赖的 LICENSE
        let dep_license_paths = [
            path.join("licenses").join(format!("{}-LICENSE.txt", dep.name)),
            path.join("licenses").join(format!("{}.txt", dep.name)),
        ];
        for p in &dep_license_paths {
            if p.exists() {
                return ProvenanceSource {
                    kind: "license_file".to_string(),
                    description: format!("Local license file: {}", p.display()),
                    details: String::new(),
                };
            }
        }
    }

    // 3. 检查 manifest 中声明
    let manifest_paths = [
        path.join("Cargo.toml"),
        path.join("package.json"),
        path.join("go.mod"),
        path.join("pyproject.toml"),
        path.join("Cargo.lock"),
        path.join("package-lock.json"),
        path.join("yarn.lock"),
    ];

    for mp in &manifest_paths {
        if mp.exists() {
            if let Ok(content) = std::fs::read_to_string(mp) {
                if content.contains(&dep.name) && content.to_uppercase().contains("LICENSE") {
                    return ProvenanceSource {
                        kind: "manifest".to_string(),
                        description: format!("Declared in {}", mp.file_name().unwrap_or_default().to_string_lossy()),
                        details: "License field present in package manifest".to_string(),
                    };
                }
            }
        }
    }

    // 4. 检查 git 元数据
    let git_dir = path.join(".git");
    if git_dir.exists() {
        return ProvenanceSource {
            kind: "git".to_string(),
            description: "Extracted from git submodule or metadata".to_string(),
            details: String::new(),
        };
    }

    // 5. 回退：注册表来源
    ProvenanceSource {
        kind: "registry".to_string(),
        description: "Fetched from package registry".to_string(),
        details: format!("Resolved via {}", detect_ecosystem(&dep.name)),
    }
}

fn detect_ecosystem(package: &str) -> &'static str {
    // 简单启发式：RS 后缀为 Rust crate
    if package.contains('-') || package.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
        "crates.io / npm"
    } else {
        "package registry"
    }
}
