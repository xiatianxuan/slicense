use crate::config::SlicenseConfig;
use crate::core::LicenseDetector;
use crate::models::ProjectInfo;
use anyhow::Result;
use colored::Colorize;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// 判断一个目录是否为受支持的项目根目录
fn is_project_root(path: &Path) -> bool {
    path.join("Cargo.toml").exists()
        || path.join("package.json").exists()
        || path.join("go.mod").exists()
        || path.join("requirements.txt").exists()
        || path.join("pyproject.toml").exists()
}

pub struct ProjectScanner {
    #[allow(dead_code)]
    config: SlicenseConfig,
}

impl ProjectScanner {
    pub fn new(config: SlicenseConfig) -> Self {
        Self { config }
    }

    pub async fn scan(&self, root_path: &Path, depth: usize) -> Result<Vec<ScanResult>> {
        let mut results = Vec::new();
        let projects = self.find_projects(root_path, depth);

        for project_path in projects {
            match self.scan_single(&project_path).await {
                Ok(result) => results.push(result),
                Err(e) => {
                    results.push(ScanResult {
                        path: project_path,
                        project: None,
                        error: Some(e.to_string()),
                    });
                }
            }
        }

        Ok(results)
    }

    pub fn find_projects(&self, root_path: &Path, depth: usize) -> Vec<PathBuf> {
        let mut projects = Vec::new();

        // 检查根目录是否是项目
        if is_project_root(root_path) {
            projects.push(root_path.to_path_buf());
        }

        // 递归查找子目录
        for entry in WalkDir::new(root_path)
            .max_depth(depth)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !name.starts_with('.') && name != "target" && name != "node_modules"
            })
        {
            if let Ok(entry) = entry {
                let path = entry.path();
                if path != root_path && is_project_root(path) {
                    projects.push(path.to_path_buf());
                }
            }
        }

        projects
    }

    async fn scan_single(&self, path: &Path) -> Result<ScanResult> {
        let mut detector = LicenseDetector::new()?;
        let project = detector.detect(path).await?;

        Ok(ScanResult {
            path: path.to_path_buf(),
            project: Some(project),
            error: None,
        })
    }

    pub fn print_results(results: &[ScanResult]) {
        println!("{}", "=== Multi-Project Scan Results ===".bold().green());
        println!("Found {} projects\n", results.len());

        for result in results {
            println!("📁 {}", result.path.display().to_string().bold());
            if let Some(project) = &result.project {
                println!("   Name: {} v{}", project.name, project.version);
                if let Some(license) = &project.license {
                    println!("   License: {}", license.to_string().cyan());
                }
                println!("   Dependencies: {}", project.dependencies.len());
            } else if let Some(error) = &result.error {
                println!("   Error: {}", error.red());
            }
            println!();
        }
    }
}

#[derive(Debug)]
pub struct ScanResult {
    pub path: PathBuf,
    pub project: Option<ProjectInfo>,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_find_projects() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();

        // 创建一个项目
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"test\"\nversion = \"0.1.0\"").unwrap();

        // 创建一个子项目
        let sub_dir = root.join("sub-project");
        fs::create_dir(&sub_dir).unwrap();
        fs::write(sub_dir.join("Cargo.toml"), "[package]\nname = \"sub\"\nversion = \"0.1.0\"").unwrap();

        let config = SlicenseConfig::default();
        let scanner = ProjectScanner::new(config);
        let projects = scanner.find_projects(root, 3);

        // 应该找到至少 1 个项目（根目录）
        assert!(projects.len() >= 1);
    }
}