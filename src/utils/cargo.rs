use crate::models::{ProjectInfo, Dependency, LicenseType};
use anyhow::{Context, Result};
use serde::{Deserialize};
use std::path::Path;
use std::fs;

#[derive(Debug, Clone, Deserialize)]
pub struct CargoToml {
    pub package: Option<Package>,
    pub dependencies: Option<std::collections::HashMap<String, DependencySpec>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub license: Option<String>,
    pub description: Option<String>,
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DependencySpec {
    Simple(String),
    Detailed(DependencyDetail),
}

#[derive(Debug, Clone, Deserialize)]
pub struct DependencyDetail {
    pub version: Option<String>,
    pub path: Option<String>,
    pub git: Option<String>,
    pub branch: Option<String>,
    pub tag: Option<String>,
    pub features: Option<Vec<String>>,
    pub optional: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CargoLock {
    pub package: Vec<LockPackage>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LockPackage {
    pub name: String,
    pub version: String,
    pub source: Option<String>,
    pub checksum: Option<String>,
}

pub struct CargoParser;

impl CargoParser {
    pub fn parse_cargo_toml(path: &Path) -> Result<CargoToml> {
        let cargo_toml_path = path.join("Cargo.toml");
        let content = fs::read_to_string(&cargo_toml_path)
            .context(format!("Failed to read Cargo.toml at {:?}", cargo_toml_path))?;
        toml::from_str(&content).context("Failed to parse Cargo.toml")
    }

    pub fn parse_cargo_lock(path: &Path) -> Result<CargoLock> {
        let cargo_lock_path = path.join("Cargo.lock");
        let content = fs::read_to_string(&cargo_lock_path)
            .context(format!("Failed to read Cargo.lock at {:?}", cargo_lock_path))?;
        toml::from_str(&content).context("Failed to parse Cargo.lock")
    }

    pub fn get_package_info(path: &Path) -> Result<Package> {
        let cargo_toml = Self::parse_cargo_toml(path)?;
        cargo_toml.package.context("No package section found in Cargo.toml")
    }

    pub fn get_direct_dependencies(path: &Path) -> Result<Vec<String>> {
        let cargo_toml = Self::parse_cargo_toml(path)?;
        let deps = cargo_toml.dependencies.unwrap_or_default();
        Ok(deps.keys().cloned().collect())
    }

    pub fn get_all_dependencies(path: &Path) -> Result<Vec<LockPackage>> {
        let cargo_lock = Self::parse_cargo_lock(path)?;
        Ok(cargo_lock.package)
    }

    #[allow(dead_code)]
    pub fn get_dependency_version(name: &str, path: &Path) -> Result<Option<String>> {
        let cargo_lock = Self::parse_cargo_lock(path)?;
        let pkg = cargo_lock.package.iter().find(|p| p.name == name);
        Ok(pkg.map(|p| p.version.clone()))
    }

    /// 解析完整项目信息（供 PackageManager trait 使用）
    pub fn parse_project(path: &Path) -> Result<ProjectInfo> {
        let package = Self::get_package_info(path)?;
        let direct_deps = Self::get_direct_dependencies(path).unwrap_or_default();
        let all_deps = Self::get_all_dependencies(path).unwrap_or_default();

        let project_license = package.license.as_deref().map(LicenseType::from_str);

        let dependencies: Vec<Dependency> = all_deps
            .into_iter()
            .filter(|p| p.name != package.name || p.version != package.version)
            .map(|p| {
                let is_direct = direct_deps.contains(&p.name);
                Dependency {
                    name: p.name,
                    version: p.version,
                    license: None,
                    repository: None,
                    description: None,
                    is_direct,
                }
            })
            .collect();

        Ok(ProjectInfo {
            name: package.name,
            version: package.version,
            license: project_license,
            dependencies,
        })
    }
}