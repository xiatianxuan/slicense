use crate::models::{Dependency, ProjectInfo};
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// Java Maven/Gradle 项目解析器
pub struct MavenParser;

impl MavenParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        let pom_path = project_path.join("pom.xml");
        if pom_path.exists() {
            return Self::parse_pom(&pom_path);
        }

        // 尝试 Gradle
        let gradle_path = project_path.join("build.gradle");
        let gradle_kts_path = project_path.join("build.gradle.kts");
        if gradle_path.exists() {
            return Self::parse_gradle(&gradle_path, false);
        }
        if gradle_kts_path.exists() {
            return Self::parse_gradle(&gradle_kts_path, true);
        }

        Err(anyhow::anyhow!(
            "No pom.xml or build.gradle found at {:?}",
            project_path
        ))
    }

    fn parse_pom(path: &Path) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;

        let name = Self::extract_xml_tag(&content, "artifactId")
            .unwrap_or_else(|| "unknown".to_string());
        let version = Self::extract_xml_tag(&content, "version")
            .unwrap_or_else(|| "0.0.0".to_string());
        let license_name = Self::extract_xml_tag(&content, "licenseName")
            .or_else(|| {
                // 从 <licenses><license><name> 提取
                let license_block = Self::extract_block(&content, "<licenses>", "</licenses>")?;
                Self::extract_xml_tag(&license_block, "name")
            });

        let mut dependencies = Vec::new();

        // 解析 <dependencies> 块
        if let Some(deps_block) = Self::extract_block(&content, "<dependencies>", "</dependencies>") {
            let mut remaining = deps_block.as_str();
            while let Some(dep_start) = remaining.find("<dependency>") {
                remaining = &remaining[dep_start..];
                if let Some(dep_end) = remaining.find("</dependency>") {
                    let dep_xml = &remaining[..dep_end + "</dependency>".len()];
                    if let Some(dep) = Self::parse_dependency_xml(dep_xml) {
                        dependencies.push(dep);
                    }
                    remaining = &remaining[dep_end + "</dependency>".len()..];
                } else {
                    break;
                }
            }
        }

        Ok(ProjectInfo {
            name,
            version,
            license: license_name.map(|l| crate::models::LicenseType::from_str(&l)),
            dependencies,
        })
    }

    fn parse_dependency_xml(xml: &str) -> Option<Dependency> {
        let group_id = Self::extract_xml_tag(xml, "groupId").unwrap_or_default();
        let artifact_id = Self::extract_xml_tag(xml, "artifactId").unwrap_or_default();
        let version = Self::extract_xml_tag(xml, "version").unwrap_or_else(|| "latest".to_string());
        let scope = Self::extract_xml_tag(xml, "scope").unwrap_or_else(|| "compile".to_string());

        if artifact_id.is_empty() {
            return None;
        }

        let name = if group_id.is_empty() {
            artifact_id
        } else {
            format!("{}:{}", group_id, artifact_id)
        };

        let is_direct = scope != "test" && scope != "provided";

        Some(Dependency {
            name,
            version,
            license: None,
            spdx_expression: None,
            repository: None,
            description: None,
            is_direct,
        })
    }

    fn parse_gradle(path: &Path, _is_kts: bool) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;

        let name = Self::extract_gradle_prop(&content, "name")
            .unwrap_or_else(|| {
                // 尝试从 rootProject.name 提取
                Self::extract_gradle_prop(&content, "rootProject.name")
                    .unwrap_or_else(|| "unknown".to_string())
            });
        let version = Self::extract_gradle_prop(&content, "version")
            .unwrap_or_else(|| "0.0.0".to_string());

        let mut dependencies = Vec::new();

        // 匹配 implementation/compile/api 等
        let dep_patterns = [
            "implementation", "compile", "api", "runtimeOnly",
            "compileOnly", "testImplementation", "testCompile",
        ];

        for line in content.lines() {
            let line = line.trim();
            for pattern in &dep_patterns {
                if line.starts_with(pattern) || line.contains(&format!("{}(", pattern)) {
                    if let Some(dep) = Self::parse_gradle_dep_line(line) {
                        dependencies.push(dep);
                    }
                }
            }
        }

        Ok(ProjectInfo {
            name,
            version,
            license: None,
            dependencies,
        })
    }

    fn parse_gradle_dep_line(line: &str) -> Option<Dependency> {
        // 格式: implementation 'group:artifact:version'
        // 或:   implementation("group:artifact:version")
        let content = line
            .split(|c| c == '\'' || c == '"')
            .filter(|s| s.contains(':'))
            .next()?;

        let parts: Vec<&str> = content.split(':').collect();
        if parts.len() >= 2 {
            let name = format!("{}:{}", parts[0], parts[1]);
            let version = if parts.len() >= 3 {
                parts[2].to_string()
            } else {
                "latest".to_string()
            };
            let is_direct = !line.contains("testImplementation") && !line.contains("testCompile");
            Some(Dependency {
                name,
                version,
                license: None,
                spdx_expression: None,
                repository: None,
                description: None,
                is_direct,
            })
        } else {
            None
        }
    }

    fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
        let open = format!("<{}>", tag);
        let close = format!("</{}>", tag);
        let start = xml.find(&open)? + open.len();
        let end = xml[start..].find(&close)? + start;
        Some(xml[start..end].trim().to_string())
    }

    fn extract_block(xml: &str, start_tag: &str, end_tag: &str) -> Option<String> {
        let start = xml.find(start_tag)? + start_tag.len();
        let end = xml[start..].find(end_tag)? + start;
        Some(xml[start..end].to_string())
    }

    fn extract_gradle_prop(content: &str, prop: &str) -> Option<String> {
        for line in content.lines() {
            let line = line.trim();
            // 格式: name = 'value' 或 name = "value"
            if line.starts_with(prop) {
                if let Some(eq_pos) = line.find('=') {
                    let value = line[eq_pos + 1..].trim();
                    let value = value.trim_matches(|c| c == '\'' || c == '"' || c == ' ');
                    if !value.is_empty() {
                        return Some(value.to_string());
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_pom_basic() {
        let temp_dir = TempDir::new().unwrap();
        let pom = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
    <groupId>com.example</groupId>
    <artifactId>my-app</artifactId>
    <version>1.0.0</version>
    <dependencies>
        <dependency>
            <groupId>org.springframework</groupId>
            <artifactId>spring-core</artifactId>
            <version>5.3.0</version>
        </dependency>
        <dependency>
            <groupId>junit</groupId>
            <artifactId>junit</artifactId>
            <version>4.13</version>
            <scope>test</scope>
        </dependency>
    </dependencies>
</project>"#;
        fs::write(temp_dir.path().join("pom.xml"), pom).unwrap();

        let project = MavenParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "my-app");
        assert_eq!(project.version, "1.0.0");
        assert_eq!(project.dependencies.len(), 2);

        let spring = project.dependencies.iter().find(|d| d.name.contains("spring-core")).unwrap();
        assert_eq!(spring.version, "5.3.0");
        assert!(spring.is_direct);

        let junit = project.dependencies.iter().find(|d| d.name.contains("junit")).unwrap();
        assert!(!junit.is_direct); // test scope
    }

    #[test]
    fn test_parse_gradle_basic() {
        let temp_dir = TempDir::new().unwrap();
        let gradle = r#"
plugins {
    id 'java'
}

group = 'com.example'
name = 'my-gradle-app'
version = '2.0.0'

dependencies {
    implementation 'org.springframework:spring-core:5.3.0'
    implementation("com.google.guava:guava:31.0-jre")
    testImplementation 'junit:junit:4.13'
}
"#;
        fs::write(temp_dir.path().join("build.gradle"), gradle).unwrap();

        let project = MavenParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "my-gradle-app");
        assert_eq!(project.version, "2.0.0");
        assert!(project.dependencies.len() >= 2);
    }

    #[test]
    fn test_extract_xml_tag() {
        assert_eq!(
            MavenParser::extract_xml_tag("<artifactId>test</artifactId>", "artifactId"),
            Some("test".to_string())
        );
    }

    #[test]
    fn test_extract_gradle_prop() {
        let content = "name = 'my-app'\nversion = '1.0.0'";
        assert_eq!(
            MavenParser::extract_gradle_prop(content, "name"),
            Some("my-app".to_string())
        );
        assert_eq!(
            MavenParser::extract_gradle_prop(content, "version"),
            Some("1.0.0".to_string())
        );
    }
}
