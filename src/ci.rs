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
                } else if !self.config.is_license_allowed(&license_str) {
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

    /// 生成 GitHub Actions CI 模板
    pub fn generate_github_actions() -> String {
        r#"name: License Check

on:
  push:
    branches: [ main, develop ]
  pull_request:
    branches: [ main ]

jobs:
  license-check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install slicense
        run: cargo install slicense

      - name: Check license compatibility
        run: slicense check --ci .

      - name: Generate license report
        run: slicense report --format json --output license-report.json .

      - name: Upload report
        uses: actions/upload-artifact@v4
        with:
          name: license-report
          path: license-report.json
"#.to_string()
    }

    /// 生成 GitLab CI 模板
    pub fn generate_gitlab_ci() -> String {
        r#"license-check:
  image: rust:latest
  stage: test
  before_script:
    - cargo install slicense
  script:
    - slicense check --ci .
    - slicense report --format json --output license-report.json
  artifacts:
    paths:
      - license-report.json
    expire_in: 1 week
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
    - if: $CI_COMMIT_BRANCH == "main"
    - if: $CI_COMMIT_BRANCH == "develop"
"#.to_string()
    }

    /// 生成 CI 模板文件
    pub fn generate_ci_template(platform: &str, output_dir: &std::path::Path) -> Result<()> {
        use std::fs;

        match platform {
            "github" => {
                let dir = output_dir.join(".github").join("workflows");
                fs::create_dir_all(&dir)?;
                let path = dir.join("license-check.yml");
                if path.exists() {
                    let existing = fs::read_to_string(&path)?;
                    if existing.contains("license-check") {
                        println!("  ⚠ license-check workflow already exists in {}", path.display());
                        return Ok(());
                    }
                }
                fs::write(&path, Self::generate_github_actions())?;
                println!("  ✓ Created {}", path.display());
            }
            "gitlab" => {
                let path = output_dir.join(".gitlab-ci.yml");
                // 如果文件已存在，追加到末尾
                if path.exists() {
                    let existing = fs::read_to_string(&path)?;
                    if existing.contains("license-check") {
                        println!("  ⚠ license-check job already exists in {}", path.display());
                        return Ok(());
                    }
                    let mut content = existing;
                    if !content.ends_with('\n') {
                        content.push('\n');
                    }
                    content.push_str(&Self::generate_gitlab_ci());
                    fs::write(&path, content)?;
                } else {
                    fs::write(&path, Self::generate_gitlab_ci())?;
                }
                println!("  ✓ Created/Updated {}", path.display());
            }
            _ => {
                anyhow::bail!("Unsupported CI platform: '{}'. Use 'github' or 'gitlab'", platform);
            }
        }
        Ok(())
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
                    spdx_expression: None,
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