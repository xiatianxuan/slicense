use crate::models::ProjectInfo;
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
pub struct SPDXDocument {
    pub spdx_version: String,
    pub data_license: String,
    pub spdx_id: String,
    pub name: String,
    pub document_namespace: String,
    pub creation_info: CreationInfo,
    pub packages: Vec<SPDXPackage>,
    pub relationships: Vec<SPDXRelationship>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreationInfo {
    pub created: String,
    pub creators: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SPDXPackage {
    pub spdx_id: String,
    pub name: String,
    pub version_info: String,
    pub download_location: String,
    pub files_analyzed: bool,
    pub license_concluded: String,
    pub license_declared: String,
    pub copyright_text: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SPDXRelationship {
    pub spdx_element_id: String,
    pub relationship_type: String,
    pub related_spdx_element: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CycloneDXBom {
    #[serde(rename = "bomFormat")]
    pub bom_format: String,
    pub spec_version: String,
    pub version: i32,
    pub metadata: CycloneDXMetadata,
    pub components: Vec<CycloneDXComponent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CycloneDXMetadata {
    pub timestamp: String,
    pub component: CycloneDXComponent,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CycloneDXComponent {
    #[serde(rename = "type")]
    pub component_type: String,
    pub name: String,
    pub version: String,
    pub licenses: Vec<CycloneDXLicense>,
    pub purl: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CycloneDXLicense {
    pub license: CycloneDXLicenseId,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CycloneDXLicenseId {
    pub id: String,
}

pub struct SBOMGenerator;

impl SBOMGenerator {
    /// 清理 SPDX ID 中的非法字符（只允许 [a-zA-Z0-9.-]）
    fn sanitize_spdx_id(name: &str) -> String {
        name.chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
            .collect()
    }

    /// 清理 URI 组件中的不安全字符
    fn sanitize_uri_component(s: &str) -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~'))
            .collect()
    }

    /// 根据依赖名推断 purl 类型
    fn infer_purl_type(dep: &crate::models::Dependency) -> &'static str {
        let name = &dep.name;
        if name.starts_with('@') || (!name.contains(':') && !name.contains('/') && dep.repository.as_deref().map_or(false, |r| r.contains("npmjs"))) {
            "pkg:npm"
        } else if name.starts_with("github.com/") {
            "pkg:golang"
        } else if name.contains(':') {
            "pkg:maven"
        } else {
            "pkg:cargo"
        }
    }

    pub fn generate_spdx(project: &ProjectInfo) -> SPDXDocument {
        let now = Utc::now().to_rfc3339();

        let mut packages = Vec::new();
        let mut relationships = Vec::new();

        // 添加项目本身
        let project_id = format!("SPDXRef-Package-{}", Self::sanitize_spdx_id(&project.name));
        packages.push(SPDXPackage {
            spdx_id: project_id.clone(),
            name: project.name.clone(),
            version_info: project.version.clone(),
            download_location: "NOASSERTION".to_string(),
            files_analyzed: false,
            license_concluded: project.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "NOASSERTION".to_string()),
            license_declared: project.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "NOASSERTION".to_string()),
            copyright_text: "NOASSERTION".to_string(),
        });

        // 添加依赖
        for dep in &project.dependencies {
            let dep_id = format!("SPDXRef-Package-{}-{}", Self::sanitize_spdx_id(&dep.name), dep.version);
            packages.push(SPDXPackage {
                spdx_id: dep_id.clone(),
                name: dep.name.clone(),
                version_info: dep.version.clone(),
                download_location: dep.repository.clone()
                    .unwrap_or_else(|| "NOASSERTION".to_string()),
                files_analyzed: false,
                license_concluded: dep.license.as_ref()
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "NOASSERTION".to_string()),
                license_declared: dep.license.as_ref()
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "NOASSERTION".to_string()),
                copyright_text: "NOASSERTION".to_string(),
            });

            relationships.push(SPDXRelationship {
                spdx_element_id: project_id.clone(),
                relationship_type: "DEPENDS_ON".to_string(),
                related_spdx_element: dep_id,
            });
        }

        SPDXDocument {
            spdx_version: "SPDX-2.3".to_string(),
            data_license: "CC0-1.0".to_string(),
            spdx_id: "SPDXRef-DOCUMENT".to_string(),
            name: format!("{}-{}", project.name, project.version),
            document_namespace: format!(
                "https://spdx.org/spdxdocs/{}-{}-{}",
                Self::sanitize_uri_component(&project.name),
                Self::sanitize_uri_component(&project.version),
                Utc::now().timestamp()
            ),
            creation_info: CreationInfo {
                created: now,
                creators: vec!["Tool: slicense".to_string()],
            },
            packages,
            relationships,
        }
    }

    pub fn generate_cyclonedx(project: &ProjectInfo) -> CycloneDXBom {
        let now = Utc::now().to_rfc3339();

        let mut components = Vec::new();

        for dep in &project.dependencies {
            let license_str = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());

            let purl_type = Self::infer_purl_type(dep);
            let purl = format!(
                "{}/{}@{}",
                purl_type,
                Self::sanitize_uri_component(&dep.name),
                Self::sanitize_uri_component(&dep.version)
            );

            components.push(CycloneDXComponent {
                component_type: "library".to_string(),
                name: dep.name.clone(),
                version: dep.version.clone(),
                licenses: vec![CycloneDXLicense {
                    license: CycloneDXLicenseId {
                        id: license_str,
                    },
                }],
                purl,
            });
        }

        CycloneDXBom {
            bom_format: "CycloneDX".to_string(),
            spec_version: "1.5".to_string(),
            version: 1,
            metadata: CycloneDXMetadata {
                timestamp: now,
                component: CycloneDXComponent {
                    component_type: "application".to_string(),
                    name: project.name.clone(),
                    version: project.version.clone(),
                    licenses: vec![CycloneDXLicense {
                        license: CycloneDXLicenseId {
                            id: project.license.as_ref()
                                .map(|l| l.to_string())
                                .unwrap_or_else(|| "UNKNOWN".to_string()),
                        },
                    }],
                    purl: format!("pkg:cargo/{}@{}", project.name, project.version),
                },
            },
            components,
        }
    }

    pub fn export_spdx(project: &ProjectInfo, output: &Path) -> Result<()> {
        let doc = Self::generate_spdx(project);
        let json = serde_json::to_string_pretty(&doc)?;
        fs::write(output, json)?;
        Ok(())
    }

    pub fn export_cyclonedx(project: &ProjectInfo, output: &Path) -> Result<()> {
        let bom = Self::generate_cyclonedx(project);
        let json = serde_json::to_string_pretty(&bom)?;
        fs::write(output, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Dependency, LicenseType};

    fn create_test_project() -> ProjectInfo {
        ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "serde".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: Some("https://github.com/serde-rs/serde".to_string()),
                    description: None,
                    is_direct: true,
                },
            ],
        }
    }

    #[test]
    fn test_spdx_generation() {
        let project = create_test_project();
        let doc = SBOMGenerator::generate_spdx(&project);

        assert_eq!(doc.spdx_version, "SPDX-2.3");
        assert_eq!(doc.name, "test-project-0.1.0");
        assert!(!doc.packages.is_empty());
    }

    #[test]
    fn test_cyclonedx_generation() {
        let project = create_test_project();
        let bom = SBOMGenerator::generate_cyclonedx(&project);

        assert_eq!(bom.bom_format, "CycloneDX");
        assert_eq!(bom.metadata.component.name, "test-project");
        assert!(!bom.components.is_empty());
    }
}