use crate::config::SlicenseConfig;
use crate::models::{CompatibilityReport, ProjectInfo};
use anyhow::Result;
use colored::Colorize;

pub struct CiRunner {
    config: SlicenseConfig,
}

impl CiRunner {
    pub fn new(config: SlicenseConfig) -> Self {
        Self { config }
    }

    pub fn run_check(&self, project: &ProjectInfo, report: &CompatibilityReport) -> Result<CiResult> {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        // 检查禁止的许可证
        for dep in &project.dependencies {
            // 跳过被忽略的包
            if self.config.is_package_ignored(&dep.name) {
                continue;
            }

            if let Some(license) = &dep.license {
                let license_str = license.to_string();

                // 跳过被忽略的许可证
                if self.config.is_license_ignored(&license_str) {
                    continue;
                }

                if self.config.is_license_denied(&license_str) {
                    errors.push(format!(
                        "Package '{}' uses denied license: {}",
                        dep.name, license_str
                    ));
                }

                if !self.config.is_license_allowed(&license_str) {
                    warnings.push(format!(
                        "Package '{}' uses non-allowed license: {}",
                        dep.name, license_str
                    ));
                }
            }
        }

        // 检查兼容性报告
        for error in &report.errors {
            errors.push(format!(
                "{} ({}) ↔ {} ({})",
                error.package1, error.license1,
                error.package2, error.license2
            ));
        }

        for warning in &report.warnings {
            warnings.push(format!(
                "{}: {}",
                warning.package, warning.message
            ));
        }

        let success = if self.config.ci.fail_on_error && !errors.is_empty() {
            false
        } else if self.config.ci.fail_on_warning && !warnings.is_empty() {
            false
        } else {
            true
        };

        Ok(CiResult {
            success,
            errors,
            warnings,
        })
    }

    pub fn print_result(&self, result: &CiResult) {
        if result.success {
            println!("{}", "✓ CI Check Passed".green().bold());
        } else {
            println!("{}", "✗ CI Check Failed".red().bold());
        }

        if !result.errors.is_empty() {
            println!("\n{}", "Errors:".red().bold());
            for error in &result.errors {
                println!("  ✗ {}", error.red());
            }
        }

        if !result.warnings.is_empty() {
            println!("\n{}", "Warnings:".yellow().bold());
            for warning in &result.warnings {
                println!("  ⚠ {}", warning.yellow());
            }
        }
    }
}

#[derive(Debug)]
pub struct CiResult {
    pub success: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{LicenseType, Dependency};

    fn create_test_project() -> ProjectInfo {
        ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep1".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        }
    }

    #[test]
    fn test_ci_pass_with_allowed_licenses() {
        let mut config = SlicenseConfig::default();
        config.ci.allowed_licenses = vec!["MIT".to_string()];

        let runner = CiRunner::new(config);
        let project = create_test_project();
        let report = CompatibilityReport {
            project_name: "test".to_string(),
            is_compatible: true,
            warnings: vec![],
            errors: vec![],
            suggestions: vec![],
        };

        let result = runner.run_check(&project, &report).unwrap();
        assert!(result.success);
    }

    #[test]
    fn test_ci_fail_with_denied_licenses() {
        let mut config = SlicenseConfig::default();
        config.ci.denied_licenses = vec!["MIT".to_string()];

        let runner = CiRunner::new(config);
        let project = create_test_project();
        let report = CompatibilityReport {
            project_name: "test".to_string(),
            is_compatible: true,
            warnings: vec![],
            errors: vec![],
            suggestions: vec![],
        };

        let result = runner.run_check(&project, &report).unwrap();
        assert!(!result.success);
    }
}