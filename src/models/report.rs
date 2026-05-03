use serde::{Deserialize, Serialize};
use super::LicenseType;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseReport {
    pub project_name: String,
    pub project_version: String,
    pub project_license: Option<LicenseType>,
    pub generated_at: String,
    pub dependencies: Vec<DependencyReport>,
    pub summary: ReportSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyReport {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    pub license_text: Option<String>,
    pub repository: Option<String>,
    pub is_direct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportSummary {
    pub total_dependencies: usize,
    pub direct_dependencies: usize,
    pub transitive_dependencies: usize,
    pub license_distribution: HashMap<String, usize>,
    pub has_copyleft: bool,
    pub copyleft_packages: Vec<String>,
    pub unknown_licenses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityReport {
    pub project_name: String,
    pub is_compatible: bool,
    pub warnings: Vec<CompatibilityWarning>,
    pub errors: Vec<CompatibilityError>,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityWarning {
    pub package: String,
    pub license: LicenseType,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityError {
    pub package1: String,
    pub license1: LicenseType,
    pub package2: String,
    pub license2: LicenseType,
    pub reason: String,
}