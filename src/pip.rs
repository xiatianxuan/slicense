use crate::models::{Dependency, LicenseType, ProjectInfo};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct PipParser;

impl PipParser {
    pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
        // 优先读取 pyproject.toml
        let pyproject_path = project_path.join("pyproject.toml");
        if pyproject_path.exists() {
            return Self::parse_pyproject(&pyproject_path);
        }

        // 回退到 requirements.txt
        let requirements_path = project_path.join("requirements.txt");
        if requirements_path.exists() {
            return Self::parse_requirements(&requirements_path);
        }

        Err(anyhow::anyhow!(
            "No pyproject.toml or requirements.txt found at {:?}",
            project_path
        ))
    }

    fn parse_pyproject(path: &Path) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;
        let pyproject: PyProject = toml::from_str(&content).context("Failed to parse pyproject.toml")?;

        let name = pyproject
            .project
            .as_ref()
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| "unknown".to_string());
        let version = pyproject
            .project
            .as_ref()
            .and_then(|p| p.version.clone())
            .unwrap_or_else(|| "0.0.0".to_string());
        let license = pyproject
            .project
            .as_ref()
            .and_then(|p| p.license.as_deref())
            .map(LicenseType::from_str);

        let mut dependencies = Vec::new();

        // 从 [project.dependencies] 解析
        if let Some(project) = &pyproject.project {
            for dep_str in &project.dependencies {
                if let Some(dep) = Self::parse_requirement(dep_str) {
                    dependencies.push(dep);
                }
            }
        }

        // 从 [project.optional-dependencies] 解析
        if let Some(project) = &pyproject.project {
            for (_, deps) in &project.optional_dependencies {
                for dep_str in deps {
                    if let Some(dep) = Self::parse_requirement(dep_str) {
                        dependencies.push(dep);
                    }
                }
            }
        }

        Ok(ProjectInfo {
            name,
            version,
            license,
            dependencies,
        })
    }

    fn parse_requirements(path: &Path) -> Result<ProjectInfo> {
        let content =
            fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;
        let mut dependencies = Vec::new();

        for line in content.lines() {
            let line = line.trim();
            // 跳过空行和注释
            if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
                continue;
            }
            if let Some(dep) = Self::parse_requirement(line) {
                dependencies.push(dep);
            }
        }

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

    fn parse_requirement(req: &str) -> Option<Dependency> {
        // 处理 URL 依赖
        if req.starts_with("http") || req.starts_with("git+") {
            return None;
        }

        // 保留原始字符串用于版本解析，只在解析包名时去掉 extras
        let raw = req.trim();

        // 解析 name 和 version specifier
        // 支持: ==, >=, <=, ~=, !=, >, <
        let separators = ["==", ">=", "<=", "~=", "!=", ">", "<"];
        let mut name = String::new();
        let mut version = "*".to_string();

        // 先找到 extras 部分的结束位置
        let name_end = if let Some(bracket_start) = raw.find('[') {
            if let Some(bracket_end) = raw[bracket_start..].find(']') {
                bracket_start + bracket_end + 1
            } else {
                raw.len()
            }
        } else {
            0
        };

        // 从 extras 结束后开始找版本号
        let after_name = if name_end > 0 { &raw[name_end..] } else { raw };

        for sep in &separators {
            if let Some(pos) = after_name.find(sep) {
                // 包名是 extras 之前的部分（去掉 extras）
                name = if name_end > 0 {
                    raw[..name_end].split('[').next().unwrap_or(&raw[..name_end]).trim().to_string()
                } else {
                    raw[..pos].trim().to_string()
                };
                let ver_part = after_name[pos + sep.len()..].trim();
                if let Some(comma_pos) = ver_part.find(',') {
                    version = format!("{}{}", sep, ver_part[..comma_pos].trim());
                } else {
                    version = format!("{}{}", sep, ver_part);
                }
                break;
            }
        }

        if name.is_empty() {
            // 没有版本约束，整个字符串就是包名
            name = raw.split('[').next().unwrap_or(raw).trim().to_string();
        }

        // 跳过环境标记
        if let Some(semi_pos) = name.find(';') {
            name = name[..semi_pos].trim().to_string();
        }

        if name.is_empty() {
            return None;
        }

        Some(Dependency {
            name,
            version,
            license: None,
            repository: None,
            description: None,
            is_direct: true,
        })
    }
}

#[derive(Debug, serde::Deserialize)]
struct PyProject {
    project: Option<PyProjectMeta>,
}

#[derive(Debug, serde::Deserialize)]
struct PyProjectMeta {
    name: Option<String>,
    version: Option<String>,
    license: Option<String>,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default, rename = "optional-dependencies")]
    optional_dependencies: HashMap<String, Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_requirements_txt() {
        let temp_dir = TempDir::new().unwrap();
        let content = r#"# This is a comment
requests>=2.28.0
flask==3.0.0
numpy>=1.24,<2.0
pandas~=2.0
pyjwt!=2.0.0
-c constraints.txt
"#;
        fs::write(temp_dir.path().join("requirements.txt"), content).unwrap();

        let project = PipParser::parse_project(temp_dir.path()).unwrap();
        assert!(project.dependencies.len() >= 4);

        let requests = project.dependencies.iter().find(|d| d.name == "requests").unwrap();
        assert_eq!(requests.version, ">=2.28.0");

        let flask = project.dependencies.iter().find(|d| d.name == "flask").unwrap();
        assert_eq!(flask.version, "==3.0.0");

        let numpy = project.dependencies.iter().find(|d| d.name == "numpy").unwrap();
        assert_eq!(numpy.version, ">=1.24");
    }

    #[test]
    fn test_parse_pyproject_toml() {
        let temp_dir = TempDir::new().unwrap();
        let content = r#"
[project]
name = "my-python-app"
version = "1.0.0"
license = "MIT"
dependencies = [
    "requests>=2.28.0",
    "click>=8.0",
]

[project.optional-dependencies]
dev = ["pytest>=7.0", "black>=23.0"]
"#;
        fs::write(temp_dir.path().join("pyproject.toml"), content).unwrap();

        let project = PipParser::parse_project(temp_dir.path()).unwrap();
        assert_eq!(project.name, "my-python-app");
        assert_eq!(project.version, "1.0.0");
        assert_eq!(project.license, Some(LicenseType::Mit));
        // 2 direct + 2 optional dev deps = 4
        assert_eq!(project.dependencies.len(), 4, "Expected 4 deps (2 main + 2 dev), got: {:?}", project.dependencies.iter().map(|d| &d.name).collect::<Vec<_>>());
    }

    #[test]
    fn test_parse_requirement_with_extras() {
        let dep = PipParser::parse_requirement("requests[security]>=2.28.0").unwrap();
        assert_eq!(dep.name, "requests");
        assert_eq!(dep.version, ">=2.28.0");
    }

    #[test]
    fn test_parse_requirement_with_env_marker() {
        let dep = PipParser::parse_requirement("importlib-metadata; python_version < '3.8'").unwrap();
        assert_eq!(dep.name, "importlib-metadata");
    }
}
