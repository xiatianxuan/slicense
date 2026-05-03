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
                if license.is_copyleft() {
                    warnings.push(CompatibilityWarning {
                        package: dep.name.clone(),
                        license: license.clone(),
                        message: "This is a copyleft license that may require your project to use the same license".to_string(),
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
                if let Some(dep_license) = &dep.license {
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
        pairs.insert("GPL-2.0:GPL-3.0".to_string(), "GPL-2.0 and GPL-3.0 are incompatible due to additional restrictions in GPL-3.0".to_string());
        pairs.insert("Apache-2.0:GPL-2.0".to_string(), "Apache-2.0 is not compatible with GPL-2.0 due to patent clause restrictions".to_string());
        pairs.insert("GPL-2.0:MIT".to_string(), "GPL-2.0 code cannot be included in MIT projects without relicensing".to_string());
        pairs.insert("GPL-3.0:MIT".to_string(), "GPL-3.0 code cannot be included in MIT projects without relicensing".to_string());
        pairs
    }

    fn is_compatible(project_license: &LicenseType, dep_license: &LicenseType) -> bool {
        // Permissive project licenses are generally compatible with most dependencies
        if project_license.is_permissive() {
            return true;
        }

        // GPL project can use most things
        match project_license {
            LicenseType::Gpl2 | LicenseType::Gpl3 | LicenseType::Agpl3 => {
                // GPL can incorporate permissive licenses
                if dep_license.is_permissive() {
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
                // GPL-2 can use GPL-2
                if matches!(project_license, LicenseType::Gpl2) {
                    return matches!(dep_license, LicenseType::Gpl2 | LicenseType::Lgpl2);
                }
                false
            }
            LicenseType::Lgpl2 => {
                dep_license.is_permissive()
                    || matches!(dep_license, LicenseType::Lgpl2 | LicenseType::Gpl2)
            }
            LicenseType::Lgpl3 => {
                dep_license.is_permissive()
                    || matches!(dep_license, LicenseType::Lgpl3 | LicenseType::Gpl3)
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
