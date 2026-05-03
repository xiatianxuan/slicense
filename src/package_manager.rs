use crate::models::ProjectInfo;
use anyhow::Result;
use std::path::Path;

/// 通用包管理器 trait，各语言生态实现此 trait
pub trait PackageManager {
    /// 检测指定目录是否为该生态的项目
    fn detect(project_path: &Path) -> bool;

    /// 解析项目信息，返回 ProjectInfo
    fn parse(project_path: &Path) -> Result<ProjectInfo>;

    /// 获取该生态的标识文件名（如 "Cargo.toml", "package.json"）
    fn manifest_name(&self) -> &str;
}

/// 项目类型枚举
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectType {
    Cargo,
    Npm,
    Pip,
    Go,
    Unknown,
}

/// 自动检测项目类型
pub fn detect_project_type(project_path: &Path) -> ProjectType {
    if project_path.join("Cargo.toml").exists() {
        ProjectType::Cargo
    } else if project_path.join("package.json").exists() {
        ProjectType::Npm
    } else if project_path.join("go.mod").exists() {
        ProjectType::Go
    } else if project_path.join("requirements.txt").exists()
        || project_path.join("pyproject.toml").exists()
    {
        ProjectType::Pip
    } else {
        ProjectType::Unknown
    }
}

/// 根据项目类型解析项目信息
pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
    let project_type = detect_project_type(project_path);
    match project_type {
        ProjectType::Cargo => crate::utils::cargo::CargoParser::parse_project(project_path),
        ProjectType::Npm => crate::npm::NpmParser::parse_project(project_path),
        ProjectType::Go => crate::gomod::GoParser::parse_project(project_path),
        ProjectType::Pip => crate::pip::PipParser::parse_project(project_path),
        ProjectType::Unknown => Err(anyhow::anyhow!(
            "Unable to detect project type at {:?}. Supported: Cargo, npm, Go, pip.",
            project_path
        )),
    }
}
