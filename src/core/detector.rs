use crate::models::{Dependency, LicenseType, ProjectInfo};
use crate::utils::{CargoParser, CratesIoClient};
use anyhow::Result;
use colored::Colorize;
use std::path::Path;

pub struct LicenseDetector {
    client: CratesIoClient,
}

impl LicenseDetector {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: CratesIoClient::new()?,
        })
    }

    pub async fn detect(&mut self, path: &Path) -> Result<ProjectInfo> {
        let package = CargoParser::get_package_info(path)?;
        let direct_deps = CargoParser::get_direct_dependencies(path)?;
        let all_deps = CargoParser::get_all_dependencies(path)?;

        let mut dependencies = Vec::new();

        for lock_pkg in all_deps {
            // Skip the project itself
            if lock_pkg.name == package.name && lock_pkg.version == package.version {
                continue;
            }

            let is_direct = direct_deps.contains(&lock_pkg.name);
            let license_str = self.client.get_license(&lock_pkg.name, &lock_pkg.version).await?;
            let license = license_str.map(|s| LicenseType::from_str(&s));

            dependencies.push(Dependency {
                name: lock_pkg.name,
                version: lock_pkg.version,
                license,
                repository: None,
                description: None,
                is_direct,
            });
        }

        let project_license = package.license.map(|s| LicenseType::from_str(&s));

        Ok(ProjectInfo {
            name: package.name,
            version: package.version,
            license: project_license,
            dependencies,
        })
    }

    pub fn print_detection_results(project: &ProjectInfo) {
        println!("\n{}", "=== License Detection Results ===".bold().green());
        println!("Project: {} v{}", project.name.bold(), project.version);
        if let Some(license) = &project.license {
            println!("License: {}", license.to_string().cyan());
        }

        let direct_count = project.dependencies.iter().filter(|d| d.is_direct).count();
        let transitive_count = project.dependencies.len() - direct_count;

        println!("\n{}", "Dependencies:".bold());
        println!("  Direct: {}", direct_count.to_string().yellow());
        println!("  Transitive: {}", transitive_count.to_string().yellow());
        println!("  Total: {}", project.dependencies.len().to_string().yellow());

        println!("\n{}", "Dependency Details:".bold());
        for dep in &project.dependencies {
            let dep_type = if dep.is_direct { "direct" } else { "transitive" };
            let license_str = match &dep.license {
                Some(l) => l.to_string().green().to_string(),
                None => "UNKNOWN".red().to_string(),
            };
            println!("  {} v{} [{}] - {}", dep.name, dep.version, dep_type, license_str);
        }
    }
}