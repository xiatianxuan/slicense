use crate::models::{Dependency, ProjectInfo};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub struct DartParser;

#[derive(Debug, Deserialize)]
struct PubspecYaml {
    name: Option<String>,
    version: Option<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
    license: Option<String>,
    #[serde(default)]
    dependencies: Option<serde_yaml::Value>,
    #[serde(default)]
    dev_dependencies: Option<serde_yaml::Value>,
}

impl DartParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        let pubspec_path = project_path.join("pubspec.yaml");
        if !pubspec_path.exists() {
            return Err(anyhow::anyhow!(
                "No pubspec.yaml found at {:?}",
                project_path
            ));
        }

        let content = fs::read_to_string(&pubspec_path)
            .context(format!("Failed to read {:?}", pubspec_path))?;

        let pubspec: PubspecYaml =
            serde_yaml::from_str(&content).context("Failed to parse pubspec.yaml")?;

        let name = pubspec.name.unwrap_or_else(|| "unknown".to_string());
        let version = pubspec.version.unwrap_or_else(|| "0.0.0".to_string());
        let license = pubspec.license.map(|l| crate::models::LicenseType::from_str(&l));

        let mut dependencies = Vec::new();

        // 解析 dependencies
        if let Some(deps) = &pubspec.dependencies {
            Self::parse_deps(deps, true, &mut dependencies);
        }

        // 解析 dev_dependencies
        if let Some(dev_deps) = &pubspec.dev_dependencies {
            Self::parse_deps(dev_deps, false, &mut dependencies);
        }

        Ok(ProjectInfo {
            name,
            version,
            license,
            dependencies,
        })
    }

    fn parse_deps(value: &serde_yaml::Value, is_direct: bool, result: &mut Vec<Dependency>) {
        if let Some(mapping) = value.as_mapping() {
            for (key, val) in mapping {
                let name = key.as_str().unwrap_or_default().to_string();
                if name.is_empty() {
                    continue;
                }

                let version = match val {
                    // 简单字符串版本: dependency: ^1.0.0
                    serde_yaml::Value::String(v) => v.clone(),
                    // Map 格式: dependency: {version: ^1.0.0, hosted: ...}
                    serde_yaml::Value::Mapping(m) => {
                        m.get(&serde_yaml::Value::String("version".to_string()))
                            .and_then(|v| v.as_str())
                            .unwrap_or("*")
                            .to_string()
                    }
                    // git 依赖: dependency: {git: ...}
                    serde_yaml::Value::Null => "any".to_string(),
                    _ => "*".to_string(),
                };

                result.push(Dependency {
                    name,
                    version,
                    license: None,
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_pubspec_basic() {
        let temp_dir = TempDir::new().unwrap();
        let yaml = r#"
name: my_flutter_app
version: 1.0.0
description: A sample Flutter application.
license: MIT

dependencies:
  flutter:
    sdk: flutter
  http: ^0.13.0
  provider: ^6.0.0

dev_dependencies:
  flutter_test:
    sdk: flutter
  lint: ^1.0.0
"#;
        fs::write(temp_dir.path().join("pubspec.yaml"), yaml).unwrap();

        let project = DartParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "my_flutter_app");
        assert_eq!(project.version, "1.0.0");
        assert_eq!(project.license, Some(crate::models::LicenseType::Mit));
        assert!(project.dependencies.len() >= 4);

        let http = project.dependencies.iter().find(|d| d.name == "http").unwrap();
        assert_eq!(http.version, "^0.13.0");
        assert!(http.is_direct);

        let lint = project.dependencies.iter().find(|d| d.name == "lint").unwrap();
        assert!(!lint.is_direct);
    }

    #[test]
    fn test_parse_pubspec_simple_versions() {
        let temp_dir = TempDir::new().unwrap();
        let yaml = r#"
name: simple_app
version: 0.1.0

dependencies:
  json_annotation: ^4.0.0
  equatable: ^2.0.0
"#;
        fs::write(temp_dir.path().join("pubspec.yaml"), yaml).unwrap();

        let project = DartParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.dependencies.len(), 2);
    }
}
