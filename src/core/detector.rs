use crate::models::{Dependency, LicenseType, ProjectInfo};
use crate::package_manager;
use crate::registry::RegistryClient;
use crate::spdx::SpdxExpression;
use crate::utils::{CargoParser, CratesIoClient};
use anyhow::Result;
use colored::Colorize;
use std::path::Path;

pub struct LicenseDetector {
    cargo_client: CratesIoClient,
    registry: RegistryClient,
}

impl LicenseDetector {
    pub fn new() -> Result<Self> {
        Ok(Self {
            cargo_client: CratesIoClient::new()?,
            registry: RegistryClient::new()?,
        })
    }

    /// 检测项目许可证（支持所有生态）
    pub async fn detect(&mut self, path: &Path) -> Result<ProjectInfo> {
        let project_type = package_manager::detect_project_type(path);

        match project_type {
            package_manager::ProjectType::Cargo => self.detect_cargo(path).await,
            package_manager::ProjectType::Npm => self.detect_with_registry(path, "npm").await,
            package_manager::ProjectType::Pip => self.detect_with_registry(path, "pypi").await,
            package_manager::ProjectType::Go => self.detect_with_registry(path, "go").await,
            package_manager::ProjectType::Maven => self.detect_with_registry(path, "maven").await,
            _ => {
                let mut project = package_manager::parse_project(path)?;
                self.fill_missing_licenses(&mut project).await?;
                Ok(project)
            }
        }
    }

    /// Cargo 生态检测（使用 crates.io API + Cargo.lock）
    async fn detect_cargo(&mut self, path: &Path) -> Result<ProjectInfo> {
        let package = CargoParser::get_package_info(path)?;
        let direct_deps = CargoParser::get_direct_dependencies(path)?;
        let all_deps = CargoParser::get_all_dependencies(path)?;

        let mut dependencies = Vec::new();

        for lock_pkg in all_deps {
            if lock_pkg.name == package.name && lock_pkg.version == package.version {
                continue;
            }

            let is_direct = direct_deps.contains(&lock_pkg.name);
            let license_str = self.cargo_client.get_license(&lock_pkg.name, &lock_pkg.version).await?;

            let (license, spdx_expression) = Self::parse_license_field(license_str.as_deref());

            dependencies.push(Dependency {
                name: lock_pkg.name,
                version: lock_pkg.version,
                license,
                spdx_expression,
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

    /// 通用生态检测（使用 registry API 填充许可证）
    async fn detect_with_registry(&mut self, path: &Path, ecosystem: &str) -> Result<ProjectInfo> {
        let mut project = package_manager::parse_project(path)?;

        for dep in &mut project.dependencies {
            if dep.license.is_some() {
                continue;
            }

            let license_str = match ecosystem {
                "npm" => self.registry.get_npm_license(&dep.name, &dep.version).await.ok().flatten(),
                "pypi" => self.registry.get_pypi_license(&dep.name, &dep.version).await.ok().flatten(),
                "go" => self.registry.get_go_license(&dep.name, &dep.version).await.ok().flatten(),
                "maven" => {
                    // Maven 使用 group:artifact 格式
                    let parts: Vec<&str> = dep.name.splitn(2, ':').collect();
                    if parts.len() == 2 {
                        self.registry.get_maven_license(parts[0], parts[1], &dep.version).await.ok().flatten()
                    } else {
                        None
                    }
                }
                _ => None,
            };

            let (license, spdx_expression) = Self::parse_license_field(license_str.as_deref());
            dep.license = license;
            dep.spdx_expression = spdx_expression;
        }

        Ok(project)
    }

    /// 填充缺失的许可证信息（使用 registry API）
    async fn fill_missing_licenses(&mut self, project: &mut ProjectInfo) -> Result<()> {
        let ecosystem = self.detect_ecosystem_from_deps(project);
        for dep in &mut project.dependencies {
            if dep.license.is_some() {
                continue;
            }

            let license_str = match ecosystem.as_str() {
                "npm" => self.registry.get_npm_license(&dep.name, &dep.version).await.ok().flatten(),
                "pypi" => self.registry.get_pypi_license(&dep.name, &dep.version).await.ok().flatten(),
                "go" => self.registry.get_go_license(&dep.name, &dep.version).await.ok().flatten(),
                _ => None,
            };

            let (license, spdx_expression) = Self::parse_license_field(license_str.as_deref());
            dep.license = license;
            dep.spdx_expression = spdx_expression;
        }
        Ok(())
    }

    /// 从依赖特征推断生态系统
    fn detect_ecosystem_from_deps(&self, project: &ProjectInfo) -> String {
        // 简单启发式：检查依赖名格式
        if project.dependencies.iter().any(|d| d.name.contains('/') || d.name.starts_with('@')) {
            return "npm".to_string();
        }
        if project.dependencies.iter().any(|d| d.name.starts_with("github.com/")) {
            return "go".to_string();
        }
        "unknown".to_string()
    }

    /// 解析许可证字段，尝试 SPDX 表达式解析
    fn parse_license_field(license_str: Option<&str>) -> (Option<LicenseType>, Option<SpdxExpression>) {
        match license_str {
            Some(s) => {
                match SpdxExpression::parse(s) {
                    Ok(expr) => {
                        let primary = expr.primary_license();
                        (Some(primary), Some(expr))
                    }
                    Err(_) => {
                        (Some(LicenseType::from_str(s)), None)
                    }
                }
            }
            None => (None, None),
        }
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