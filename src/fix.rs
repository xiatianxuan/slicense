use crate::config::SlicenseConfig;
use crate::core::LicenseGenerator;
use crate::models::ProjectInfo;
use crate::package_manager;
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
            generator.generate(license_type, author, None, Some(&project.name), &license_file)?;

            actions.push(FixAction {
                action_type: FixActionType::CreatedLicense,
                description: format!("Created LICENSE file with {} license", license_type),
                file: Some(license_file.to_string_lossy().to_string()),
            });
        }

        // 根据项目类型检查 manifest 中是否有 license 字段
        let project_type = package_manager::detect_project_type(project_path);
        match project_type {
            package_manager::ProjectType::Cargo => {
                self.check_cargo_license(project_path, &mut actions);
            }
            package_manager::ProjectType::Npm => {
                self.check_npm_license(project_path, &mut actions);
            }
            package_manager::ProjectType::Pip => {
                self.check_python_license(project_path, &mut actions);
            }
            _ => {}
        }

        Ok(FixResult {
            actions,
            success: true,
        })
    }

    fn check_cargo_license(&self, project_path: &Path, actions: &mut Vec<FixAction>) {
        let cargo_toml = project_path.join("Cargo.toml");
        if cargo_toml.exists() {
            let content = std::fs::read_to_string(&cargo_toml).unwrap_or_default();
            let parsed: Result<crate::utils::cargo::CargoToml, _> = toml::from_str(&content);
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
    }

    fn check_npm_license(&self, project_path: &Path, actions: &mut Vec<FixAction>) {
        let package_json = project_path.join("package.json");
        if package_json.exists() {
            let content = std::fs::read_to_string(&package_json).unwrap_or_default();
            #[derive(serde::Deserialize)]
            struct Pkg { license: Option<serde_json::Value> }
            let has_license = serde_json::from_str::<Pkg>(&content)
                .ok()
                .and_then(|p| p.license)
                .is_some();

            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding 'license': \"{}\" to package.json",
                            license
                        ),
                        file: Some(package_json.to_string_lossy().to_string()),
                    });
                }
            }
        }
    }

    fn check_python_license(&self, project_path: &Path, actions: &mut Vec<FixAction>) {
        let pyproject = project_path.join("pyproject.toml");
        if pyproject.exists() {
            let content = std::fs::read_to_string(&pyproject).unwrap_or_default();
            let has_license = content.contains("license");
            if !has_license {
                if let Some(license) = &self.config.default_license {
                    actions.push(FixAction {
                        action_type: FixActionType::SuggestedFix,
                        description: format!(
                            "Consider adding license = \"{}\" to pyproject.toml",
                            license
                        ),
                        file: Some(pyproject.to_string_lossy().to_string()),
                    });
                }
            }
        }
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
}