use serde::{Deserialize, Serialize};
use super::LicenseType;
use crate::spdx::SpdxExpression;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    /// SPDX 表达式（当许可证字段包含复杂表达式时）
    pub spdx_expression: Option<SpdxExpression>,
    pub repository: Option<String>,
    pub description: Option<String>,
    pub is_direct: bool,
}

impl Dependency {
    /// 从许可证字符串创建 Dependency，自动解析 SPDX 表达式
    pub fn with_license_str(
        name: String,
        version: String,
        license_str: Option<&str>,
        repository: Option<String>,
        description: Option<String>,
        is_direct: bool,
    ) -> Self {
        let (license, spdx_expression) = match license_str {
            Some(s) => match SpdxExpression::parse(s) {
                Ok(expr) => {
                    let primary = expr.primary_license();
                    (Some(primary), Some(expr))
                }
                Err(_) => (Some(LicenseType::from_str(s)), None),
            },
            None => (None, None),
        };

        Self {
            name,
            version,
            license,
            spdx_expression,
            repository,
            description,
            is_direct,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    pub license: Option<LicenseType>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CargoToml {
    pub package: Option<Package>,
    pub dependencies: Option<std::collections::HashMap<String, DependencySpec>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub license: Option<String>,
    pub description: Option<String>,
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DependencySpec {
    Simple(String),
    Detailed(DependencyDetail),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyDetail {
    pub version: Option<String>,
    pub path: Option<String>,
    pub git: Option<String>,
    pub branch: Option<String>,
    pub tag: Option<String>,
    pub features: Option<Vec<String>>,
    pub optional: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CargoLock {
    pub package: Vec<LockPackage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockPackage {
    pub name: String,
    pub version: String,
    pub source: Option<String>,
    pub checksum: Option<String>,
}