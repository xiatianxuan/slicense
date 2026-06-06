use crate::models::ProjectInfo;
use anyhow::Result;
use chrono::Datelike;
use std::fs;
use std::path::Path;

pub struct ComplianceGenerator;

/// 移除控制字符（换行、制表等），防止注入 NOTICE 文件的格式
fn sanitize_field(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .collect()
}

impl ComplianceGenerator {
    /// 生成 NOTICE 文件（Apache 风格，列出所有依赖的版权信息）
    pub fn generate_notice(project: &ProjectInfo) -> String {
        let mut notice = String::new();

        notice.push_str(&format!("{}\n", project.name));
        notice.push_str(&format!("{}\n", "=".repeat(project.name.len())));
        notice.push_str("\n");
        notice.push_str(&format!(
            "This product is licensed under the terms of the {} license.\n\n",
            project
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "project".to_string())
        ));

        notice.push_str("This product includes software developed by third parties.\n");
        notice.push_str("The following third-party packages are used:\n\n");

        let mut sorted_deps = project.dependencies.clone();
        sorted_deps.sort_by(|a, b| a.name.cmp(&b.name));

        for dep in &sorted_deps {
            let license = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "Unknown".to_string());
            notice.push_str(&format!("  {} v{}\n", sanitize_field(&dep.name), sanitize_field(&dep.version)));
            notice.push_str(&format!("    License: {}\n", license));
            if let Some(repo) = &dep.repository {
                notice.push_str(&format!("    URL: {}\n", sanitize_field(repo)));
            }
            notice.push('\n');
        }

        notice
    }

    /// 生成 THIRD-PARTY-NOTICES 文件（更详细的格式）
    pub fn generate_third_party(project: &ProjectInfo, author: &str) -> String {
        let year = chrono::Utc::now().year();
        let mut content = String::new();

        content.push_str(&format!(
            "THIRD-PARTY SOFTWARE NOTICES\n\
             ===========================\n\n\
             {} includes third-party software packages.\n\
             Copyright (c) {} {}\n\n",
            sanitize_field(&project.name), year, sanitize_field(author)
        ));

        let mut sorted_deps = project.dependencies.clone();
        sorted_deps.sort_by(|a, b| a.name.cmp(&b.name));

        for (i, dep) in sorted_deps.iter().enumerate() {
            let license = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "Unknown License".to_string());

            content.push_str(&format!("{}. {}\n", i + 1, sanitize_field(&dep.name)));
            content.push_str(&format!("   Version: {}\n", sanitize_field(&dep.version)));
            content.push_str(&format!("   License: {}\n", license));
            if let Some(repo) = &dep.repository {
                content.push_str(&format!("   Repository: {}\n", sanitize_field(repo)));
            }
            content.push_str("\n");
        }

        content
    }

    /// 导出 NOTICE 文件
    pub fn export_notice(project: &ProjectInfo, output: &Path) -> Result<()> {
        let content = Self::generate_notice(project);
        fs::write(output, content)?;
        Ok(())
    }

    /// 导出 THIRD-PARTY-NOTICES 文件
    pub fn export_third_party(
        project: &ProjectInfo,
        author: &str,
        output: &Path,
    ) -> Result<()> {
        let content = Self::generate_third_party(project, author);
        fs::write(output, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Dependency, LicenseType};

    fn make_project() -> ProjectInfo {
        ProjectInfo {
            name: "my-app".to_string(),
            version: "1.0.0".to_string(),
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
                Dependency {
                    name: "tokio".to_string(),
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
    fn test_notice_generation() {
        let project = make_project();
        let notice = ComplianceGenerator::generate_notice(&project);
        assert!(notice.contains("my-app"));
        assert!(notice.contains("serde"));
        assert!(notice.contains("tokio"));
        assert!(notice.contains("MIT"));
    }

    #[test]
    fn test_third_party_generation() {
        let project = make_project();
        let content = ComplianceGenerator::generate_third_party(&project, "Test Author");
        assert!(content.contains("THIRD-PARTY"));
        assert!(content.contains("Test Author"));
        assert!(content.contains("serde"));
        assert!(content.contains("https://github.com/serde-rs/serde"));
    }

    #[test]
    fn test_export_notice() {
        let project = make_project();
        let temp = tempfile::NamedTempFile::new().unwrap();
        ComplianceGenerator::export_notice(&project, temp.path()).unwrap();
        let content = std::fs::read_to_string(temp.path()).unwrap();
        assert!(content.contains("my-app"));
    }

    #[test]
    fn test_unknown_license_in_notice() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            license: None,
            dependencies: vec![Dependency {
                name: "unknown-lib".to_string(),
                version: "1.0.0".to_string(),
                license: None,
                spdx_expression: None,
                repository: None,
                description: None,
                is_direct: true,
            }],
        };
        let notice = ComplianceGenerator::generate_notice(&project);
        assert!(notice.contains("Unknown"));
    }
}
