use crate::models::ProjectInfo;
use anyhow::Result;
use std::path::Path;

/// 项目类型枚举
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectType {
    Cargo,
    Npm,
    Pip,
    Go,
    Maven,
    NuGet,
    Ruby,
    Dart,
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
    } else if project_path.join("pom.xml").exists()
        || project_path.join("build.gradle").exists()
        || project_path.join("build.gradle.kts").exists()
    {
        ProjectType::Maven
    } else if project_path.join("packages.config").exists() || has_csproj(project_path) {
        ProjectType::NuGet
    } else if project_path.join("Gemfile").exists() {
        ProjectType::Ruby
    } else if project_path.join("pubspec.yaml").exists() {
        ProjectType::Dart
    } else {
        ProjectType::Unknown
    }
}

fn has_csproj(path: &Path) -> bool {
    std::fs::read_dir(path)
        .ok()
        .map(|entries| {
            entries.flatten().any(|e| {
                e.path().extension().map(|ext| ext == "csproj").unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// 根据项目类型解析项目信息
pub fn parse_project(project_path: &Path) -> Result<ProjectInfo> {
    let project_type = detect_project_type(project_path);
    match project_type {
        ProjectType::Cargo => crate::utils::cargo::CargoParser::parse_project(project_path),
        ProjectType::Npm => crate::npm::NpmParser::parse_project(project_path),
        ProjectType::Go => crate::gomod::GoParser::parse_project(project_path),
        ProjectType::Pip => crate::pip::PipParser::parse_project(project_path),
        ProjectType::Maven => crate::maven::MavenParser::parse_project(project_path),
        ProjectType::NuGet => crate::nuget::NuGetParser::parse_project(project_path),
        ProjectType::Ruby => crate::ruby::RubyParser::parse_project(project_path),
        ProjectType::Dart => crate::dart::DartParser::parse_project(project_path),
        ProjectType::Unknown => Err(anyhow::anyhow!(
            "Unable to detect project type at {:?}. Supported: Cargo, npm, Go, pip, Maven, NuGet, Ruby, Dart.",
            project_path
        )),
    }
}
