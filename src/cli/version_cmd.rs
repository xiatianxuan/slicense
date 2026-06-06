use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, package: String) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 查找指定包
    for dep in &project.dependencies {
        if dep.name == package {
            let lic = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            let kind = if dep.is_direct { "direct" } else { "transitive" };

            if matches!(output::format(), output::OutputFormat::Json) {
                #[derive(serde::Serialize)]
                struct PkgInfo {
                    name: String,
                    version: String,
                    license: String,
                    kind: String,
                }
                output::json(&PkgInfo {
                    name: dep.name.clone(),
                    version: dep.version.clone(),
                    license: lic,
                    kind: kind.to_string(),
                });
            } else {
                println!(
                    "{} v{} [{}] ({})",
                    dep.name.bold(),
                    dep.version.green(),
                    lic.cyan(),
                    kind
                );
            }
            return Ok(());
        }
    }

    // 尝试用 CargoParser 精确查找（仅在 Cargo 项目有效）
    if crate::package_manager::detect_project_type(&path)
        == crate::package_manager::ProjectType::Cargo
    {
        if let Ok(Some(ver)) = crate::utils::CargoParser::get_dependency_version(&package, &path) {
            let lic = project
                .dependencies
                .iter()
                .find(|d| d.name == package)
                .and_then(|d| d.license.as_ref().map(|l| l.to_string()))
                .unwrap_or_else(|| "UNKNOWN".to_string());

            if matches!(output::format(), output::OutputFormat::Json) {
                #[derive(serde::Serialize)]
                struct PkgInfo {
                    name: String,
                    version: String,
                    license: String,
                }
                output::json(&PkgInfo {
                    name: package.clone(),
                    version: ver,
                    license: lic,
                });
            } else {
                println!("{} v{} [{}]", package.bold(), ver.green(), lic.cyan());
            }
            return Ok(());
        }
    }

    anyhow::bail!("Package '{}' not found in project dependencies", package);
}
