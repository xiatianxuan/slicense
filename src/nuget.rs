use crate::models::{Dependency, ProjectInfo};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub struct NuGetParser;

#[derive(Debug, Deserialize)]
struct PackagesConfig {
    #[serde(rename = "package", default)]
    packages: Vec<PackageEntry>,
}

#[derive(Debug, Deserialize)]
struct PackageEntry {
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@version")]
    version: String,
    #[serde(rename = "@targetFramework", default)]
    _target_framework: Option<String>,
}

impl NuGetParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        // 优先 packages.config (旧格式)
        let packages_config_path = project_path.join("packages.config");
        if packages_config_path.exists() {
            return Self::parse_packages_config(&packages_config_path);
        }

        // 尝试 .csproj (新格式)
        if let Ok(entries) = fs::read_dir(project_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "csproj").unwrap_or(false) {
                    return Self::parse_csproj(&path);
                }
            }
        }

        Err(anyhow::anyhow!(
            "No packages.config or .csproj found at {:?}",
            project_path
        ))
    }

    fn parse_packages_config(path: &Path) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;
        let config: PackagesConfig =
            quick_xml::de::from_str(&content).context("Failed to parse packages.config")?;

        let dependencies: Vec<Dependency> = config
            .packages
            .iter()
            .map(|p| Dependency {
                name: p.id.clone(),
                version: p.version.clone(),
                license: None,
                spdx_expression: None,
                repository: None,
                description: None,
                is_direct: true,
            })
            .collect();

        Ok(ProjectInfo {
            name: path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            version: "0.0.0".to_string(),
            license: None,
            dependencies,
        })
    }

    fn parse_csproj(path: &Path) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;

        let name = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let mut dependencies = Vec::new();

        // 解析 <PackageReference Include="..." Version="..." />
        let mut remaining = content.as_str();
        while let Some(start) = remaining.find("PackageReference") {
            remaining = &remaining[start..];
            let line_end = remaining.find('>').unwrap_or(remaining.len());
            let line = &remaining[..line_end + 1];

            let include = Self::extract_attr(line, "Include")
                .or_else(|| Self::extract_attr(line, "Update"));
            let version = Self::extract_attr(line, "Version");

            if let (Some(pkg_name), Some(ver)) = (include, version) {
                dependencies.push(Dependency {
                    name: pkg_name,
                    version: ver,
                    license: None,
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                });
            }

            remaining = &remaining[line_end + 1..];
        }

        // 也解析 <Version> 标签获取项目版本
        let version = Self::extract_xml_tag(&content, "Version")
            .unwrap_or_else(|| "0.0.0".to_string());

        Ok(ProjectInfo {
            name,
            version,
            license: None,
            dependencies,
        })
    }

    fn extract_attr(xml: &str, attr: &str) -> Option<String> {
        let pattern = format!("{}=\"", attr);
        let start = xml.find(&pattern)? + pattern.len();
        let end = xml[start..].find('"')?;
        Some(xml[start..start + end].to_string())
    }

    fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
        let open = format!("<{}>", tag);
        let close = format!("</{}>", tag);
        let start = xml.find(&open)? + open.len();
        let end = xml[start..].find(&close)? + start;
        Some(xml[start..end].trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_packages_config() {
        let temp_dir = TempDir::new().unwrap();
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<packages>
  <package id="Newtonsoft.Json" version="13.0.1" targetFramework="net6.0" />
  <package id="Serilog" version="2.10.0" targetFramework="net6.0" />
</packages>"#;
        fs::write(temp_dir.path().join("packages.config"), xml).unwrap();

        let project = NuGetParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.dependencies.len(), 2);
        assert!(project.dependencies.iter().any(|d| d.name == "Newtonsoft.Json"));
    }

    #[test]
    fn test_parse_csproj() {
        let temp_dir = TempDir::new().unwrap();
        let csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <Version>1.0.0</Version>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Newtonsoft.Json" Version="13.0.1" />
    <PackageReference Include="Serilog" Version="2.10.0" />
  </ItemGroup>
</Project>"#;
        fs::write(temp_dir.path().join("MyApp.csproj"), csproj).unwrap();

        let project = NuGetParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "MyApp");
        assert_eq!(project.version, "1.0.0");
        assert_eq!(project.dependencies.len(), 2);
    }

    #[test]
    fn test_extract_attr() {
        assert_eq!(
            NuGetParser::extract_attr(r#"<PackageReference Include="Newtonsoft.Json" Version="13.0.1" />"#, "Include"),
            Some("Newtonsoft.Json".to_string())
        );
    }
}
