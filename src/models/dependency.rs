use serde::{Deserialize, Serialize};
use super::LicenseType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    pub repository: Option<String>,
    pub description: Option<String>,
    pub is_direct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    pub dependencies: Vec<Dependency>,
}