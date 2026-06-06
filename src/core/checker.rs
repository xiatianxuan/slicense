use crate::models::{CompatibilityError, CompatibilityReport, CompatibilityWarning, LicenseType, ProjectInfo};
use anyhow::Result;
use std::collections::HashMap;

pub struct CompatibilityChecker {
    strict: bool,
}

impl CompatibilityChecker {
    pub fn new(strict: bool) -> Self {
        Self { strict }
    }

    pub fn check(&self, project: &ProjectInfo) -> Result<CompatibilityReport> {
        let mut warnings = Vec::new();
        let mut errors = Vec::new();
        let mut suggestions = Vec::new();

        // Check each dependency's license
        for dep in &project.dependencies {
            // 使用 SPDX 表达式判断 copyleft（如果有）
            let has_copyleft = if let Some(spdx) = &dep.spdx_expression {
                spdx.has_copyleft()
            } else {
                dep.license.as_ref().map_or(false, |l| l.is_copyleft())
            };

            if let Some(license) = &dep.license {
                // Warn about unknown/custom licenses
                if matches!(license, LicenseType::Custom(_)) {
                    warnings.push(CompatibilityWarning {
                        package: dep.name.clone(),
                        license: license.clone(),
                        message: format!("Unknown license type: {}", license),
                    });
                }

                // Warn about copyleft licenses
                if has_copyleft {
                    warnings.push(CompatibilityWarning {
                        package: dep.name.clone(),
                        license: license.clone(),
                        message: "This is a copyleft license that may require your project to use the same license".to_string(),
                    });
                }
            } else if dep.spdx_expression.is_some() {
                // 有 SPDX 表达式但没有简单许可证（如 "MIT AND Apache-2.0"）
                if has_copyleft {
                    warnings.push(CompatibilityWarning {
                        package: dep.name.clone(),
                        license: LicenseType::Custom(dep.spdx_expression.as_ref().unwrap().to_string()),
                        message: "This dependency contains copyleft licenses in its SPDX expression".to_string(),
                    });
                }
            } else {
                warnings.push(CompatibilityWarning {
                    package: dep.name.clone(),
                    license: LicenseType::Custom("UNKNOWN".to_string()),
                    message: "License information not available".to_string(),
                });
            }
        }

        // Check for incompatible license combinations
        let license_deps: Vec<_> = self.group_by_license(project).into_iter().collect();
        let incompatible_pairs = Self::get_incompatible_pairs();

        for (i, (license1, deps1)) in license_deps.iter().enumerate() {
            for (license2, deps2) in license_deps.iter().skip(i + 1) {
                let key = Self::make_pair_key(license1, license2);
                if let Some(reason) = incompatible_pairs.get(&key) {
                    errors.push(CompatibilityError {
                        package1: deps1.first().unwrap_or(&"unknown".to_string()).clone(),
                        license1: license1.clone(),
                        package2: deps2.first().unwrap_or(&"unknown".to_string()).clone(),
                        license2: license2.clone(),
                        reason: reason.clone(),
                    });
                }
            }
        }

        // Check project license compatibility with dependencies
        if let Some(project_license) = &project.license {
            for dep in &project.dependencies {
                // 优先使用 SPDX 表达式进行兼容性检查
                if let Some(spdx) = &dep.spdx_expression {
                    if !spdx.is_compatible_with(project_license) {
                        errors.push(CompatibilityError {
                            package1: project.name.clone(),
                            license1: project_license.clone(),
                            package2: dep.name.clone(),
                            license2: dep.license.clone().unwrap_or_else(|| LicenseType::Custom(spdx.to_string())),
                            reason: format!(
                                "Project license ({}) may be incompatible with dependency license ({})",
                                project_license, spdx
                            ),
                        });
                    }
                } else if let Some(dep_license) = &dep.license {
                    if !Self::is_compatible(project_license, dep_license) {
                        errors.push(CompatibilityError {
                            package1: project.name.clone(),
                            license1: project_license.clone(),
                            package2: dep.name.clone(),
                            license2: dep_license.clone(),
                            reason: format!(
                                "Project license ({}) may be incompatible with dependency license ({})",
                                project_license, dep_license
                            ),
                        });
                    }
                }
            }
        }

        // Strict mode checks
        if self.strict {
            let unknown_count = project.dependencies.iter()
                .filter(|d| d.license.is_none() || matches!(d.license, Some(LicenseType::Custom(_))))
                .count();

            if unknown_count > 0 {
                suggestions.push(format!(
                    "Found {} dependencies with unknown or custom licenses. Consider verifying them manually.",
                    unknown_count
                ));
            }

            let copyleft_count = project.dependencies.iter()
                .filter(|d| d.license.as_ref().map_or(false, |l| l.is_copyleft()))
                .count();

            if copyleft_count > 0 {
                suggestions.push(format!(
                    "Found {} dependencies with copyleft licenses. Review their usage terms carefully.",
                    copyleft_count
                ));
            }
        }

        let is_compatible = errors.is_empty();

        Ok(CompatibilityReport {
            project_name: project.name.clone(),
            is_compatible,
            warnings,
            errors,
            suggestions,
        })
    }

    fn group_by_license(&self, project: &ProjectInfo) -> HashMap<LicenseType, Vec<String>> {
        let mut map: HashMap<LicenseType, Vec<String>> = HashMap::new();
        for dep in &project.dependencies {
            if let Some(license) = &dep.license {
                map.entry(license.clone())
                    .or_default()
                    .push(dep.name.clone());
            }
        }
        map
    }

    fn make_pair_key(l1: &LicenseType, l2: &LicenseType) -> String {
        let mut keys = vec![l1.to_string(), l2.to_string()];
        keys.sort();
        keys.join(":")
    }

    fn get_incompatible_pairs() -> HashMap<String, String> {
        let mut pairs = HashMap::new();
        // These are license-pair conflicts between *dependencies* that cannot coexist
        // regardless of the project license.
        pairs.insert("GPL-2.0:GPL-3.0".to_string(), "GPL-2.0 and GPL-3.0 are incompatible due to additional restrictions in GPL-3.0".to_string());
        pairs.insert("Apache-2.0:GPL-2.0".to_string(), "Apache-2.0 is not compatible with GPL-2.0 due to patent clause restrictions".to_string());
        pairs
    }

    /// 公开的静态兼容性检查方法，供其他模块使用
    pub fn is_compatible_static(project_license: &LicenseType, dep_license: &LicenseType) -> bool {
        Self::is_compatible(project_license, dep_license)
    }

    fn is_compatible(project_license: &LicenseType, dep_license: &LicenseType) -> bool {
        // Permissive project: strong copyleft dependencies are incompatible
        if project_license.is_permissive() {
            // AGPL-3.0, GPL-2.0, GPL-3.0 are strong copyleft —
            // they would force the project to adopt the same license
            return !matches!(
                dep_license,
                LicenseType::Agpl3 | LicenseType::Gpl2 | LicenseType::Gpl3
            );
        }

        // GPL project can use most things
        match project_license {
            LicenseType::Gpl2 | LicenseType::Gpl3 | LicenseType::Agpl3 => {
                // GPL can incorporate permissive licenses
                // BUT GPL-2.0 is incompatible with Apache-2.0 (patent clause)
                if dep_license.is_permissive() {
                    if matches!(project_license, LicenseType::Gpl2) {
                        return !matches!(dep_license, LicenseType::Apache2);
                    }
                    return true;
                }
                // MPL-2.0 is compatible with all GPL versions (Mozilla/FSF confirmed)
                if matches!(dep_license, LicenseType::Mpl2) {
                    return true;
                }
                // AGPL-3 can use GPL-3, LGPL, and AGPL-3
                if matches!(project_license, LicenseType::Agpl3) {
                    return matches!(dep_license, LicenseType::Agpl3 | LicenseType::Gpl3 | LicenseType::Lgpl2 | LicenseType::Lgpl3);
                }
                // GPL-3 can use GPL-3 and LGPL
                if matches!(project_license, LicenseType::Gpl3) {
                    return matches!(dep_license, LicenseType::Gpl3 | LicenseType::Lgpl2 | LicenseType::Lgpl3);
                }
                // GPL-2 can use GPL-2 and LGPL-2.1
                if matches!(project_license, LicenseType::Gpl2) {
                    return matches!(dep_license, LicenseType::Gpl2 | LicenseType::Lgpl2);
                }
                false
            }
            LicenseType::Lgpl2 => {
                dep_license.is_permissive()
                    || matches!(dep_license, LicenseType::Lgpl2 | LicenseType::Gpl2 | LicenseType::Mpl2)
            }
            LicenseType::Lgpl3 => {
                // LGPL-3.0 can use LGPL-3.0, LGPL-2.1, GPL-3.0, and MPL-2.0
                dep_license.is_permissive()
                    || matches!(dep_license, LicenseType::Lgpl3 | LicenseType::Lgpl2 | LicenseType::Gpl3 | LicenseType::Mpl2)
            }
            _ => true,
        }
    }

    pub fn print_report(report: &CompatibilityReport) {
        use colored::Colorize;

        println!("\n{}", "=== License Compatibility Report ===".bold().green());
        println!("Project: {}", report.project_name.bold());

        if report.is_compatible {
            println!("Status: {}", "✓ COMPATIBLE".green().bold());
        } else {
            println!("Status: {}", "✗ INCOMPATIBLE".red().bold());
        }

        if !report.errors.is_empty() {
            println!("\n{}", "Errors:".red().bold());
            for error in &report.errors {
                println!("  ✗ {} ({}) ↔ {} ({})", error.package1, error.license1, error.package2, error.license2);
                println!("    {}", error.reason.red());
            }
        }

        if !report.warnings.is_empty() {
            println!("\n{}", "Warnings:".yellow().bold());
            for warning in &report.warnings {
                println!("  ⚠ {} [{}]: {}", warning.package, warning.license, warning.message.yellow());
            }
        }

        if !report.suggestions.is_empty() {
            println!("\n{}", "Suggestions:".cyan().bold());
            for suggestion in &report.suggestions {
                println!("  → {}", suggestion.cyan());
            }
        }
    }
}
