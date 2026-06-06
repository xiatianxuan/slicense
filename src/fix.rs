use crate::config::SlicenseConfig;
use crate::core::LicenseGenerator;
use crate::models::ProjectInfo;
use anyhow::Result;
use colored::Colorize;
use std::path::Path;

pub struct AutoFixer {
    config: SlicenseConfig,
}

impl AutoFixer {
    pub fn new(config: SlicenseConfig) -> Self {
        Self { config }
    }

    pub fn fix(&self, project_path: &Path, project: &ProjectInfo) -> Result<FixResult> {
        let mut actions = Vec::new();

        // 检查是否缺少 LICENSE 文件
        let license_file = project_path.join("LICENSE");
        let license_md = project_path.join("LICENSE.md");

        if !license_file.exists() && !license_md.exists() {
            let license_type = self.config.default_license.as_deref().unwrap_or("MIT");
            let author = self.config.default_author.as_deref().unwrap_or("Unknown");

            let generator = LicenseGenerator::new();
            let content = generator.render(license_type, author, None, Some(&project.name))?;

            // 使用 create_new 原子创建，避免 TOCTOU 竞态
            use std::io::Write;
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&license_file)
            {
                Ok(mut file) => {
                    file.write_all(content.as_bytes())?;
                    actions.push(FixAction {
                        action_type: FixActionType::CreatedLicense,
                        description: format!("Created LICENSE file with {} license", license_type),
                        file: Some(license_file.to_string_lossy().to_string()),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    // 文件已被其他进程创建，跳过
                }
                Err(e) => return Err(e.into()),
            }
        }

        // 检查 Cargo.toml 中是否有 license 字段
        let cargo_toml = project_path.join("Cargo.toml");
        if cargo_toml.exists() {
            let content = std::fs::read_to_string(&cargo_toml)?;
            let parsed: Result<crate::models::CargoToml, _> = toml::from_str(&content);
            let has_license = parsed
                .ok()
                .and_then(|t| t.package)
                .and_then(|p| p.license)
                .is_some();

            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding 'license = \"{}\"' to Cargo.toml",
                            license
                        ),
                        file: Some(cargo_toml.to_string_lossy().to_string()),
                    });
                }
            }
        }

        // 检查 package.json 中是否有 license 字段
        let package_json = project_path.join("package.json");
        if package_json.exists() {
            let content = std::fs::read_to_string(&package_json)?;
            let has_license = serde_json::from_str::<serde_json::Value>(&content)
                .ok()
                .and_then(|v| v.get("license").cloned())
                .map(|l| !l.is_null())
                .unwrap_or(false);

            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding '\"license\": \"{}\"' to package.json",
                            license
                        ),
                        file: Some(package_json.to_string_lossy().to_string()),
                    });
                }
            }
        }

        // 检查 pyproject.toml 中是否有 license 字段
        let pyproject_toml = project_path.join("pyproject.toml");
        if pyproject_toml.exists() {
            let content = std::fs::read_to_string(&pyproject_toml)?;
            let has_license = toml::from_str::<toml::Value>(&content)
                .ok()
                .map(|v| {
                    // 检查 [project].license 或 [tool.poetry].license
                    v.get("project")
                        .and_then(|p| p.get("license"))
                        .or_else(|| {
                            v.get("tool")
                                .and_then(|t| t.get("poetry"))
                                .and_then(|p| p.get("license"))
                        })
                        .is_some()
                })
                .unwrap_or(false);

            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding 'license = \"{}\"' to pyproject.toml [project] section",
                            license
                        ),
                        file: Some(pyproject_toml.to_string_lossy().to_string()),
                    });
                }
            }
        }

        // 检查 pubspec.yaml 中是否有 license 字段 (Dart/Flutter)
        let pubspec_yaml = project_path.join("pubspec.yaml");
        if pubspec_yaml.exists() {
            let content = std::fs::read_to_string(&pubspec_yaml)?;
            let has_license = serde_yaml::from_str::<serde_yaml::Value>(&content)
                .ok()
                .and_then(|v| {
                    v.get("license")
                        .or_else(|| v.get("licenses"))
                        .map(|l| !l.is_null())
                })
                .unwrap_or(false);

            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding 'license: {}' to pubspec.yaml",
                            license
                        ),
                        file: Some(pubspec_yaml.to_string_lossy().to_string()),
                    });
                }
            }
        }

        Ok(FixResult {
            actions,
            success: true,
        })
    }

    pub fn print_result(&self, result: &FixResult) {
        if result.actions.is_empty() {
            println!("{}", "✓ No fixes needed".green().bold());
            return;
        }

        println!("{}", "Fix Results:".bold());
        for action in &result.actions {
            match action.action_type {
                FixActionType::CreatedLicense => {
                    println!("  {} {}", "✓".green(), action.description.green());
                }
                FixActionType::SuggestedFix => {
                    println!("  {} {}", "→".cyan(), action.description.cyan());
                }
            }
            if let Some(file) = &action.file {
                println!("    File: {}", file);
            }
        }
    }
}

#[derive(Debug)]
pub struct FixResult {
    pub actions: Vec<FixAction>,
    pub success: bool,
}

#[derive(Debug)]
pub struct FixAction {
    pub action_type: FixActionType,
    pub description: String,
    pub file: Option<String>,
}

#[derive(Debug)]
pub enum FixActionType {
    CreatedLicense,
    SuggestedFix,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_fix_creates_license() {
        let temp_dir = TempDir::new().unwrap();
        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());
        config.default_author = Some("Test Author".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        assert!(result.success);
        assert!(!result.actions.is_empty());
        assert!(temp_dir.path().join("LICENSE").exists());
    }

    #[test]
    fn test_fix_suggests_package_json_license() {
        let temp_dir = TempDir::new().unwrap();
        // 创建一个没有 license 字段的 package.json
        std::fs::write(
            temp_dir.path().join("package.json"),
            r#"{"name": "test", "version": "1.0.0"}"#,
        )
        .unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        let suggestions: Vec<_> = result
            .actions
            .iter()
            .filter(|a| matches!(a.action_type, FixActionType::SuggestedFix))
            .collect();
        // 应该有一个关于 package.json 的建议 + LICENSE 创建
        assert!(suggestions.iter().any(|a| a.description.contains("package.json")));
    }

    #[test]
    fn test_fix_no_suggestion_when_package_json_has_license() {
        let temp_dir = TempDir::new().unwrap();
        std::fs::write(
            temp_dir.path().join("package.json"),
            r#"{"name": "test", "version": "1.0.0", "license": "MIT"}"#,
        )
        .unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        let package_suggestions: Vec<_> = result
            .actions
            .iter()
            .filter(|a| a.description.contains("package.json"))
            .collect();
        assert!(package_suggestions.is_empty());
    }

    #[test]
    fn test_fix_suggests_pyproject_toml_license() {
        let temp_dir = TempDir::new().unwrap();
        // pyproject.toml 没有 [project] license
        std::fs::write(
            temp_dir.path().join("pyproject.toml"),
            "[project]\nname = \"test\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        assert!(result
            .actions
            .iter()
            .any(|a| a.description.contains("pyproject.toml")));
    }

    #[test]
    fn test_fix_suggests_pubspec_yaml_license() {
        let temp_dir = TempDir::new().unwrap();
        // pubspec.yaml 没有 license 字段
        std::fs::write(
            temp_dir.path().join("pubspec.yaml"),
            "name: test\nversion: 1.0.0\n",
        )
        .unwrap();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());

        let fixer = AutoFixer::new(config);
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            license: None,
            dependencies: vec![],
        };

        let result = fixer.fix(temp_dir.path(), &project).unwrap();
        assert!(result
            .actions
            .iter()
            .any(|a| a.description.contains("pubspec.yaml")));
    }
}