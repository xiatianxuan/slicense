use crate::models::{Dependency, ProjectInfo};
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

pub struct RubyParser;

impl RubyParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        let gemfile_path = project_path.join("Gemfile");
        if !gemfile_path.exists() {
            return Err(anyhow::anyhow!("No Gemfile found at {:?}", project_path));
        }

        let content =
            fs::read_to_string(&gemfile_path).context(format!("Failed to read {:?}", gemfile_path))?;

        let mut dependencies = Vec::new();

        for line in content.lines() {
            let line = line.trim();

            // 跳过注释和空行
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // 解析 gem 'name', 'version' 或 gem "name", "version"
            if line.starts_with("gem ") || line.starts_with("gem\t") {
                if let Some(dep) = Self::parse_gem_line(line) {
                    dependencies.push(dep);
                }
            }
        }

        // 尝试从 .gemspec 获取项目信息
        let (name, version, license) = Self::parse_gemspec(project_path)
            .unwrap_or_else(|| {
                (
                    project_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "unknown".to_string()),
                    "0.0.0".to_string(),
                    None,
                )
            });

        Ok(ProjectInfo {
            name,
            version,
            license,
            dependencies,
        })
    }

    fn parse_gem_line(line: &str) -> Option<Dependency> {
        // 格式: gem 'name', 'version' 或 gem "name", "version", options
        let line = line.strip_prefix("gem")?.trim();

        let mut parts = Vec::new();
        let mut current = String::new();
        let mut in_quote = false;
        let mut quote_char = '"';

        for c in line.chars() {
            if !in_quote && (c == '"' || c == '\'') {
                in_quote = true;
                quote_char = c;
            } else if in_quote && c == quote_char {
                in_quote = false;
                parts.push(current.clone());
                current.clear();
            } else if in_quote {
                current.push(c);
            }
        }

        if parts.len() >= 2 {
            Some(Dependency {
                name: parts[0].clone(),
                version: parts[1].clone(),
                license: None,
                spdx_expression: None,
                repository: None,
                description: None,
                is_direct: true,
            })
        } else if parts.len() == 1 {
            Some(Dependency {
                name: parts[0].clone(),
                version: "*".to_string(),
                license: None,
                spdx_expression: None,
                repository: None,
                description: None,
                is_direct: true,
            })
        } else {
            None
        }
    }

    fn parse_gemspec(project_path: &Path) -> Option<(String, String, Option<crate::models::LicenseType>)> {
        let entries = fs::read_dir(project_path).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "gemspec").unwrap_or(false) {
                let content = fs::read_to_string(&path).ok()?;
                let name = Self::extract_gemspec_field(&content, "name");
                let version = Self::extract_gemspec_field(&content, "version");
                let license = Self::extract_gemspec_field(&content, "license");
                return Some((
                    name.unwrap_or_else(|| "unknown".to_string()),
                    version.unwrap_or_else(|| "0.0.0".to_string()),
                    license.map(|l| crate::models::LicenseType::from_str(&l)),
                ));
            }
        }
        None
    }

    fn extract_gemspec_field(content: &str, field: &str) -> Option<String> {
        let pattern = format!("s.{}", field);
        for line in content.lines() {
            let line = line.trim();
            if line.contains(&pattern) && line.contains('=') {
                // 使用 splitn 避免截断含 = 的值
                let value = line.splitn(2, '=').nth(1)?.trim();
                let value = value.trim_matches(|c| c == '"' || c == '\'' || c == ' ');
                if !value.is_empty() {
                    return Some(value.to_string());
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
    fn test_parse_gemfile() {
        let temp_dir = TempDir::new().unwrap();
        let gemfile = r#"
source 'https://rubygems.org'

gem 'rails', '7.0.0'
gem "pg", "~> 1.4"
gem "puma"
gem 'redis', '>= 4.0'
"#;
        fs::write(temp_dir.path().join("Gemfile"), gemfile).unwrap();

        let project = RubyParser::parse_project(temp_dir.path()).unwrap();
        assert!(project.dependencies.len() >= 3);
        assert!(project.dependencies.iter().any(|d| d.name == "rails"));
        assert!(project.dependencies.iter().any(|d| d.name == "pg"));
        assert!(project.dependencies.iter().any(|d| d.name == "puma"));
    }

    #[test]
    fn test_parse_gem_line() {
        let dep = RubyParser::parse_gem_line("gem 'rails', '7.0.0'").unwrap();
        assert_eq!(dep.name, "rails");
        assert_eq!(dep.version, "7.0.0");

        let dep2 = RubyParser::parse_gem_line(r#"gem "pg", "~> 1.4""#).unwrap();
        assert_eq!(dep2.name, "pg");
        assert_eq!(dep2.version, "~> 1.4");

        let dep3 = RubyParser::parse_gem_line("gem 'puma'").unwrap();
        assert_eq!(dep3.name, "puma");
        assert_eq!(dep3.version, "*");
    }

    #[test]
    fn test_parse_gemspec() {
        let temp_dir = TempDir::new().unwrap();
        let gemspec = r#"
Gem::Specification.new do |s|
  s.name = 'my-gem'
  s.version = '1.2.3'
  s.license = 'MIT'
end
"#;
        fs::write(temp_dir.path().join("my-gem.gemspec"), gemspec).unwrap();

        let (name, version, license) = RubyParser::parse_gemspec(temp_dir.path()).unwrap();
        assert_eq!(name, "my-gem");
        assert_eq!(version, "1.2.3");
        assert!(license.is_some());
    }
}
