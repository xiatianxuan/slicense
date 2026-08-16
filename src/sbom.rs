use crate::models::ProjectInfo;
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// 根据包名推断生态并生成 purl（Package URL）
fn purl_for_package(name: &str, version: &str) -> String {
    // 简单启发式判断：根据命名模式或已知注册表
    if name.contains('/') {
        // GitHub 风格: Go 模块或 scoped npm 包
        if name.starts_with("github.com/") || name.starts_with("golang.org/") || name.starts_with("google.golang.org/") {
            format!("pkg:golang/{}@{}", name, version)
        } else {
            // scoped npm 包: @scope/name
            format!("pkg:npm/{}@{}", name, version)
        }
    } else if name.contains('.') && !name.contains('@') && !name.contains('!') {
        // 带点号的可能为 Go 模块路径
        format!("pkg:golang/{}@{}", name, version)
    } else {
        // 默认作为 cargo 包
        format!("pkg:cargo/{}@{}", name, version)
    }
}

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
    pub fn generate_spdx(project: &ProjectInfo) -> SPDXDocument {
        let now = Utc::now().to_rfc3339();

        let mut packages = Vec::new();
        let mut relationships = Vec::new();

        // 添加项目本身
        let project_id = format!("SPDXRef-Package-{}", project.name);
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
            let dep_id = format!("SPDXRef-Package-{}-{}", dep.name, dep.version);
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
                project.name,
                project.version,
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

            // 根据生态生成 purl
            let purl = purl_for_package(&dep.name, &dep.version);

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