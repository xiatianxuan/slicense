use crate::models::{Dependency, ProjectInfo};
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

pub struct GoParser;

impl GoParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        let go_mod_path = project_path.join("go.mod");
        let content = fs::read_to_string(&go_mod_path)
            .context(format!("Failed to read {:?}", go_mod_path))?;

        let (module_name, _go_version, deps) = Self::parse_go_mod(&content)?;

        // 尝试从 go.sum 获取更多信息
        let go_sum_path = project_path.join("go.sum");
        let _sum_entries = if go_sum_path.exists() {
            let sum_content = fs::read_to_string(&go_sum_path).unwrap_or_default();
            Self::parse_go_sum(&sum_content)
        } else {
            Vec::new()
        };

        Ok(ProjectInfo {
            name: module_name,
            version: "0.0.0".to_string(), // Go 模块版本在 go.mod 中不声明
            license: None,                // Go 模块的许可证需要从远程仓库获取
            dependencies: deps,
        })
    }

    fn parse_go_mod(content: &str) -> Result<(String, String, Vec<Dependency>)> {
        let mut module_name = String::new();
        let mut go_version = String::new();
        let mut deps = Vec::new();
        let mut in_require_block = false;

        for line in content.lines() {
            let line = line.trim();

            // 解析 module 声明
            if line.starts_with("module ") {
                module_name = line.trim_start_matches("module ").trim().to_string();
                continue;
            }

            // 解析 go 版本
            if line.starts_with("go ") {
                go_version = line.trim_start_matches("go ").trim().to_string();
                continue;
            }

            // 解析 require 块
            if line == "require (" {
                in_require_block = true;
                continue;
            }
            if in_require_block && line == ")" {
                in_require_block = false;
                continue;
            }

            if in_require_block || line.starts_with("require ") {
                let dep_line = if line.starts_with("require ") {
                    line.trim_start_matches("require ").trim()
                } else {
                    line
                };

                if let Some((name, version)) = Self::parse_require_line(dep_line) {
                    let is_indirect = dep_line.contains("// indirect");
                    let repo_url = if name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | '~')) {
                        Some(format!("https://{}", name))
                    } else {
                        None
                    };
                    deps.push(Dependency {
                        name: name.clone(),
                        version: version.clone(),
                        license: None,
                        spdx_expression: None,
                        repository: repo_url,
                        description: None,
                        is_direct: !is_indirect,
                    });
                }
            }
        }

        Ok((module_name, go_version, deps))
    }

    fn parse_require_line(line: &str) -> Option<(String, String)> {
        // 去除 "// indirect" 注释
        let line = line.split("//").next().unwrap_or(line).trim();
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            Some((parts[0].to_string(), parts[1].to_string()))
        } else {
            None
        }
    }

    fn parse_go_sum(content: &str) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[0].to_string();
                let version = parts[1]
                    .trim_end_matches("/go.mod")
                    .trim_end_matches(" h1:")
                    .to_string();
                entries.push((name, version));
            }
        }
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_go_mod_basic() {
        let temp_dir = TempDir::new().unwrap();
        let content = r#"module example.com/myproject

go 1.21

require (
    github.com/gin-gonic/gin v1.9.1
    github.com/spf13/cobra v1.8.0 // indirect
)
"#;
        fs::write(temp_dir.path().join("go.mod"), content).unwrap();

        let project = GoParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "example.com/myproject");
        assert_eq!(project.dependencies.len(), 2);

        let gin = project.dependencies.iter().find(|d| d.name == "github.com/gin-gonic/gin").unwrap();
        assert_eq!(gin.version, "v1.9.1");
        assert!(gin.is_direct);

        let cobra = project.dependencies.iter().find(|d| d.name == "github.com/spf13/cobra").unwrap();
        assert!(!cobra.is_direct);
    }

    #[test]
    fn test_parse_go_mod_single_require() {
        let temp_dir = TempDir::new().unwrap();
        let content = r#"module example.com/test

go 1.20

require github.com/pkg/errors v0.9.1
"#;
        fs::write(temp_dir.path().join("go.mod"), content).unwrap();

        let project = GoParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.dependencies.len(), 1);
        assert_eq!(project.dependencies[0].name, "github.com/pkg/errors");
    }

    #[test]
    fn test_parse_go_sum() {
        let content = r#"github.com/gin-gonic/gin v1.9.1 h1:abc123
github.com/gin-gonic/gin v1.9.1/go.mod h1:def456
"#;
        let entries = GoParser::parse_go_sum(content);
        assert!(entries.len() >= 1);
    }

    #[test]
    fn test_parse_require_line() {
        assert_eq!(
            GoParser::parse_require_line("github.com/gin-gonic/gin v1.9.1"),
            Some(("github.com/gin-gonic/gin".to_string(), "v1.9.1".to_string()))
        );
        assert_eq!(
            GoParser::parse_require_line("github.com/spf13/cobra v1.8.0 // indirect"),
            Some(("github.com/spf13/cobra".to_string(), "v1.8.0".to_string()))
        );
    }
}
