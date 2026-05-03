use crate::models::{Dependency, LicenseType, ProjectInfo};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct PackageJson {
    name: Option<String>,
    version: Option<String>,
    license: Option<LicenseField>,
    dependencies: Option<HashMap<String, String>>,
    #[serde(rename = "devDependencies")]
    dev_dependencies: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum LicenseField {
    String(String),
    Object { #[serde(rename = "type")] license_type: String },
}

#[derive(Debug, Deserialize)]
struct PackageLockJson {
    packages: Option<HashMap<String, LockPackage>>,
    // npm v1 格式
    dependencies: Option<HashMap<String, LockDep>>,
}

#[derive(Debug, Deserialize)]
struct LockPackage {
    version: Option<String>,
    license: Option<LicenseField>,
    resolved: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LockDep {
    version: Option<String>,
    license: Option<LicenseField>,
    dependencies: Option<HashMap<String, LockDep>>,
}

pub struct NpmParser;

impl NpmParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        let package_json_path = project_path.join("package.json");
        let content = fs::read_to_string(&package_json_path)
            .context(format!("Failed to read {:?}", package_json_path))?;
        let pkg: PackageJson =
            serde_json::from_str(&content).context("Failed to parse package.json")?;

        let project_license = pkg.license.as_ref().and_then(|l| match l {
            LicenseField::String(s) => Some(LicenseType::from_str(s)),
            LicenseField::Object { license_type } => Some(LicenseType::from_str(license_type)),
        });

        // 尝试从 package-lock.json 获取更详细的依赖信息
        let lock_path = project_path.join("package-lock.json");
        let mut dependencies = if lock_path.exists() {
            let lock_content = fs::read_to_string(&lock_path)
                .context(format!("Failed to read {:?}", lock_path))?;
            let lock: PackageLockJson = serde_json::from_str(&lock_content)
                .context("Failed to parse package-lock.json")?;
            Self::deps_from_lock(&lock, &pkg)
        } else {
            Self::deps_from_package_json(&pkg)
        };

        // 标记直接依赖
        let direct_deps: Vec<String> = pkg
            .dependencies
            .as_ref()
            .map(|d| d.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .chain(
                pkg.dev_dependencies
                    .as_ref()
                    .map(|d| d.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default(),
            )
            .collect();

        for dep in &mut dependencies {
            dep.is_direct = direct_deps.contains(&dep.name);
        }

        Ok(ProjectInfo {
            name: pkg.name.unwrap_or_else(|| "unknown".to_string()),
            version: pkg.version.unwrap_or_else(|| "0.0.0".to_string()),
            license: project_license,
            dependencies,
        })
    }

    fn deps_from_lock(lock: &PackageLockJson, _pkg: &PackageJson) -> Vec<Dependency> {
        let mut deps = Vec::new();

        // npm v2/v3 格式 (packages 字段)
        if let Some(packages) = &lock.packages {
            for (path, info) in packages {
                // 跳过根项目 ("")
                if path.is_empty() {
                    continue;
                }
                // 从路径提取包名 (node_modules/@scope/name 或 node_modules/name)
                let name = Self::extract_name_from_path(path);
                if name.is_empty() {
                    continue;
                }
                let version = info.version.clone().unwrap_or_else(|| "0.0.0".to_string());
                let license = info.license.as_ref().and_then(|l| match l {
                    LicenseField::String(s) => Some(LicenseType::from_str(s)),
                    LicenseField::Object { license_type } => Some(LicenseType::from_str(license_type)),
                });
                deps.push(Dependency {
                    name,
                    version,
                    license,
                    repository: info.resolved.clone(),
                    description: None,
                    is_direct: false,
                });
            }
        }

        // npm v1 格式 (dependencies 字段)
        if deps.is_empty() {
            if let Some(dependencies) = &lock.dependencies {
                Self::collect_v1_deps(dependencies, &mut deps);
            }
        }

        deps
    }

    fn collect_v1_deps(
        deps: &HashMap<String, LockDep>,
        result: &mut Vec<Dependency>,
    ) {
        for (name, info) in deps {
            let version = info.version.clone().unwrap_or_else(|| "0.0.0".to_string());
            let license = info.license.as_ref().and_then(|l| match l {
                LicenseField::String(s) => Some(LicenseType::from_str(s)),
                LicenseField::Object { license_type } => Some(LicenseType::from_str(license_type)),
            });
            result.push(Dependency {
                name: name.clone(),
                version,
                license,
                repository: None,
                description: None,
                is_direct: false,
            });
            // 递归处理嵌套依赖
            if let Some(nested) = &info.dependencies {
                Self::collect_v1_deps(nested, result);
            }
        }
    }

    fn deps_from_package_json(pkg: &PackageJson) -> Vec<Dependency> {
        let mut deps = Vec::new();
        for (name, version) in pkg
            .dependencies
            .iter()
            .flatten()
            .chain(pkg.dev_dependencies.iter().flatten())
        {
            deps.push(Dependency {
                name: name.clone(),
                version: version.clone(),
                license: None,
                repository: None,
                description: None,
                is_direct: true,
            });
        }
        deps
    }

    fn extract_name_from_path(path: &str) -> String {
        // path 格式: "node_modules/@scope/name" 或 "node_modules/name"
        let parts: Vec<&str> = path.split("node_modules/").collect();
        if let Some(rest) = parts.last() {
            let rest = rest.trim_end_matches('/');
            if rest.starts_with('@') {
                // scoped package: @scope/name
                let segments: Vec<&str> = rest.splitn(3, '/').collect();
                if segments.len() >= 2 {
                    return format!("{}/{}", segments[0], segments[1]);
                }
            }
            // 取第一段（排除嵌套的 node_modules）
            if let Some(first) = rest.split('/').next() {
                return first.to_string();
            }
        }
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_package_json_basic() {
        let temp_dir = TempDir::new().unwrap();
        let pkg = r#"{
            "name": "my-app",
            "version": "1.0.0",
            "license": "MIT",
            "dependencies": {
                "express": "^4.18.0",
                "lodash": "^4.17.0"
            }
        }"#;
        fs::write(temp_dir.path().join("package.json"), pkg).unwrap();

        let project = NpmParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "my-app");
        assert_eq!(project.version, "1.0.0");
        assert_eq!(project.license, Some(LicenseType::Mit));
        assert_eq!(project.dependencies.len(), 2);
    }

    #[test]
    fn test_parse_package_lock_v2() {
        let temp_dir = TempDir::new().unwrap();
        let pkg = r#"{
            "name": "my-app",
            "version": "1.0.0",
            "license": "MIT",
            "dependencies": { "express": "^4.18.0" }
        }"#;
        let lock = r#"{
            "name": "my-app",
            "version": "1.0.0",
            "packages": {
                "": { "name": "my-app", "version": "1.0.0" },
                "node_modules/express": { "version": "4.18.2", "license": "MIT" },
                "node_modules/accepts": { "version": "1.3.8", "license": "MIT" }
            }
        }"#;
        fs::write(temp_dir.path().join("package.json"), pkg).unwrap();
        fs::write(temp_dir.path().join("package-lock.json"), lock).unwrap();

        let project = NpmParser::parse_project(temp_dir.path()).unwrap();
        assert!(project.dependencies.len() >= 2);
    }

    #[test]
    fn test_extract_name_from_path() {
        assert_eq!(
            NpmParser::extract_name_from_path("node_modules/express"),
            "express"
        );
        assert_eq!(
            NpmParser::extract_name_from_path("node_modules/@babel/core"),
            "@babel/core"
        );
    }

    #[test]
    fn test_license_object_format() {
        let temp_dir = TempDir::new().unwrap();
        let pkg = r#"{
            "name": "test",
            "version": "1.0.0",
            "license": { "type": "Apache-2.0" }
        }"#;
        fs::write(temp_dir.path().join("package.json"), pkg).unwrap();

        let project = NpmParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.license, Some(LicenseType::Apache2));
    }
}
