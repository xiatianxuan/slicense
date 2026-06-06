//! 源码头文件许可证扫描
//!
//! 检查源码文件是否包含许可证声明

use crate::models::LicenseType;
use anyhow::Result;
use serde::Serialize;
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

/// 源码头文件扫描结果
#[derive(Debug, Serialize)]
pub struct HeaderReport {
    pub project_path: String,
    pub expected_license: String,
    pub scanned_files: usize,
    pub files_with_header: usize,
    pub files_missing_header: usize,
    pub files_with_wrong_header: usize,
    pub issues: Vec<HeaderIssue>,
}

#[derive(Debug, Serialize)]
pub struct HeaderIssue {
    pub file: String,
    pub issue_type: HeaderIssueType,
    pub details: String,
}

#[derive(Debug, Serialize)]
pub enum HeaderIssueType {
    Missing,
    Mismatch,
    Malformed,
}

impl std::fmt::Display for HeaderIssueType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeaderIssueType::Missing => write!(f, "MISSING"),
            HeaderIssueType::Mismatch => write!(f, "MISMATCH"),
            HeaderIssueType::Malformed => write!(f, "MALFORMED"),
        }
    }
}

/// 源码头文件扫描器
pub struct HeaderScanner {
    expected_license: LicenseType,
    scan_depth: usize,
}

impl HeaderScanner {
    pub fn new(expected_license: LicenseType) -> Self {
        Self {
            expected_license,
            scan_depth: 10,
        }
    }

    /// 扫描目录中的源码文件
    pub fn scan(&self, project_path: &Path) -> Result<HeaderReport> {
        let mut issues = Vec::new();
        let mut scanned_files = 0;
        let mut files_with_header = 0;
        let mut files_missing_header = 0;
        let mut files_with_wrong_header = 0;

        let expected_keywords = Self::license_keywords(&self.expected_license);

        for entry in WalkDir::new(project_path)
            .max_depth(self.scan_depth)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                // 跳过符号链接
                if e.path_is_symlink() {
                    return false;
                }
                let name = e.file_name().to_string_lossy().to_string();
                // 只过滤已知的非源码目录，不过滤所有以 . 开头的目录
                !matches!(name.as_str(),
                    ".git" | ".svn" | ".hg" | ".idea" | ".vscode"
                    | "target" | "node_modules" | "__pycache__"
                    | "vendor" | "dist" | "build" | ".next"
                )
            })
        {
            let entry = entry?;
            let path = entry.path();

            if !path.is_file() {
                continue;
            }

            // 显式跳过符号链接文件（防止读取意外位置的敏感文件）
            if entry.path_is_symlink() {
                continue;
            }

            // 只扫描源码文件
            if !Self::is_source_file(path) {
                continue;
            }

            scanned_files += 1;

            match self.check_file_header(path, &expected_keywords) {
                Ok(HeaderStatus::HasHeader) => {
                    files_with_header += 1;
                }
                Ok(HeaderStatus::Missing) => {
                    files_missing_header += 1;
                    issues.push(HeaderIssue {
                        file: path.strip_prefix(project_path)
                            .unwrap_or(path)
                            .display()
                            .to_string(),
                        issue_type: HeaderIssueType::Missing,
                        details: "No license header found".to_string(),
                    });
                }
                Ok(HeaderStatus::WrongLicense(detected)) => {
                    files_with_wrong_header += 1;
                    issues.push(HeaderIssue {
                        file: path.strip_prefix(project_path)
                            .unwrap_or(path)
                            .display()
                            .to_string(),
                        issue_type: HeaderIssueType::Mismatch,
                        details: format!("Expected '{}', found '{}'", self.expected_license, detected),
                    });
                }
                Err(_) => {
                    // 读取文件失败，跳过
                }
            }
        }

        Ok(HeaderReport {
            project_path: project_path.display().to_string(),
            expected_license: self.expected_license.to_string(),
            scanned_files,
            files_with_header,
            files_missing_header,
            files_with_wrong_header,
            issues,
        })
    }

    /// 检查单个文件的头部
    fn check_file_header(&self, path: &Path, expected_keywords: &[&str]) -> Result<HeaderStatus> {
        let content = fs::read_to_string(path)?;

        // 只检查文件头部（前 20 行或前 2000 字符）
        let header: String = content.lines().take(20).collect::<Vec<_>>().join("\n");
        let header_lower = header.to_lowercase();

        // 检查是否包含任何许可证关键词
        let has_any_license_header = header_lower.contains("license")
            || header_lower.contains("copyright")
            || header_lower.contains("permission is hereby granted")
            || header_lower.contains("spdx-license-identifier")
            || header_lower.contains("licensed under")
            || header_lower.contains("all rights reserved");

        if !has_any_license_header {
            return Ok(HeaderStatus::Missing);
        }

        // 检查是否包含期望的许可证关键词
        let has_expected = expected_keywords.iter().any(|kw| header_lower.contains(kw));

        if has_expected {
            Ok(HeaderStatus::HasHeader)
        } else {
            // 尝试检测实际的许可证
            let detected = Self::detect_license_from_header(&header_lower);
            Ok(HeaderStatus::WrongLicense(detected))
        }
    }

    /// 判断是否为源码文件
    pub fn is_source_file(path: &Path) -> bool {
        match path.extension().and_then(|e| e.to_str()) {
            Some("rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "go" | "java" | "kt"
            | "scala" | "c" | "cpp" | "h" | "hpp" | "cs" | "rb" | "swift"
            | "dart" | "lua" | "php" | "r" | "m" | "mm" | "f" | "f90"
            | "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd") => true,
            _ => false,
        }
    }

    /// 获取许可证关键词
    fn license_keywords(license: &LicenseType) -> Vec<&'static str> {
        match license {
            LicenseType::Mit => vec!["mit license", "permission is hereby granted"],
            LicenseType::Apache2 => vec!["apache license", "apache-2.0", "apache 2.0"],
            LicenseType::Bsd2 => vec!["bsd 2-clause", "bsd-2-clause"],
            LicenseType::Bsd3 => vec!["bsd 3-clause", "bsd-3-clause", "redistribution and use"],
            LicenseType::Gpl2 => vec!["gnu general public license", "gpl-2.0"],
            LicenseType::Gpl3 => vec!["gnu general public license", "gpl-3.0"],
            LicenseType::Lgpl2 => vec!["gnu lesser general public license", "lgpl-2.1"],
            LicenseType::Lgpl3 => vec!["gnu lesser general public license", "lgpl-3.0"],
            LicenseType::Agpl3 => vec!["gnu affero general public license", "agpl-3.0"],
            LicenseType::Mpl2 => vec!["mozilla public license", "mpl-2.0"],
            LicenseType::Unlicense => vec!["the unlicense", "unlicense", "public domain"],
            LicenseType::Isc => vec!["isc license"],
            LicenseType::Zlib => vec!["zlib license"],
            LicenseType::Cc0 => vec!["cc0-1.0", "creative commons zero", "public domain"],
            LicenseType::Bsl1 => vec!["boost software license", "bsl-1.0"],
            LicenseType::ZeroBsd => vec!["0bsd", "bsd zero clause"],
            LicenseType::CcBy4 => vec!["creative commons attribution", "cc-by-4.0"],
            LicenseType::Epl2 => vec!["eclipse public license", "epl-2.0"],
            LicenseType::Osl3 => vec!["open software license", "osl-3.0"],
            LicenseType::Custom(_) => vec![],
        }
    }

    /// 从头部内容检测许可证类型
    fn detect_license_from_header(header: &str) -> String {
        if header.contains("mit license") || header.contains("permission is hereby granted") {
            "MIT".to_string()
        } else if header.contains("apache license") {
            "Apache-2.0".to_string()
        } else if header.contains("gnu affero general public license") {
            "AGPL-3.0".to_string()
        } else if header.contains("gnu general public license") {
            if header.contains("version 3") || header.contains("v3") {
                "GPL-3.0".to_string()
            } else {
                "GPL-2.0".to_string()
            }
        } else if header.contains("gnu lesser general public license") {
            "LGPL".to_string()
        } else if header.contains("mozilla public license") {
            "MPL-2.0".to_string()
        } else if header.contains("bsd") {
            "BSD".to_string()
        } else if header.contains("isc license") {
            "ISC".to_string()
        } else if header.contains("eclipse public license") {
            "EPL-2.0".to_string()
        } else {
            "Unknown".to_string()
        }
    }

    /// 打印扫描报告
    pub fn print_report(report: &HeaderReport) {
        use colored::Colorize;

        println!("{}", "=== License Header Scan Report ===".bold().green());
        println!("Project: {}", report.project_path);
        println!("Expected License: {}", report.expected_license);
        println!();
        println!("Scanned files: {}", report.scanned_files);
        println!("Files with header: {}", report.files_with_header.to_string().green());
        println!("Files missing header: {}", report.files_missing_header.to_string().yellow());
        println!("Files with wrong header: {}", report.files_with_wrong_header.to_string().red());

        if !report.issues.is_empty() {
            println!("\n{}", "Issues:".bold());
            for issue in &report.issues {
                let type_str = match issue.issue_type {
                    HeaderIssueType::Missing => issue.issue_type.to_string().yellow(),
                    HeaderIssueType::Mismatch => issue.issue_type.to_string().red(),
                    HeaderIssueType::Malformed => issue.issue_type.to_string().yellow(),
                };
                println!("  [{}] {}: {}", type_str, issue.file, issue.details);
            }
        }

        if report.files_missing_header == 0 && report.files_with_wrong_header == 0 {
            println!("\n{}", "✓ All source files have correct license headers!".green().bold());
        }
    }
}

enum HeaderStatus {
    HasHeader,
    Missing,
    WrongLicense(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_scan_file_with_mit_header() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, r#"// MIT License
// Copyright (c) 2024 Test Author
// Permission is hereby granted...

fn main() {}
"#).unwrap();

        let scanner = HeaderScanner::new(LicenseType::Mit);
        let status = scanner.check_file_header(&file_path, &["mit license", "mit"]).unwrap();
        assert!(matches!(status, HeaderStatus::HasHeader));
    }

    #[test]
    fn test_scan_file_without_header() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, r#"fn main() {
    println!("Hello, world!");
}
"#).unwrap();

        let scanner = HeaderScanner::new(LicenseType::Mit);
        let status = scanner.check_file_header(&file_path, &["mit license"]).unwrap();
        assert!(matches!(status, HeaderStatus::Missing));
    }

    #[test]
    fn test_scan_file_with_wrong_header() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, r#"// Apache License
// Copyright (c) 2024 Test Author

fn main() {}
"#).unwrap();

        let scanner = HeaderScanner::new(LicenseType::Mit);
        let status = scanner.check_file_header(&file_path, &["mit license", "mit"]).unwrap();
        assert!(matches!(status, HeaderStatus::WrongLicense(_)));
    }

    #[test]
    fn test_is_source_file() {
        assert!(HeaderScanner::is_source_file(Path::new("main.rs")));
        assert!(HeaderScanner::is_source_file(Path::new("app.py")));
        assert!(HeaderScanner::is_source_file(Path::new("index.js")));
        assert!(HeaderScanner::is_source_file(Path::new("main.go")));
        assert!(!HeaderScanner::is_source_file(Path::new("README.md")));
        assert!(!HeaderScanner::is_source_file(Path::new("Cargo.toml")));
    }

    #[test]
    fn test_scan_directory() {
        let temp_dir = TempDir::new().unwrap();

        // 文件 1：有正确的许可证头
        fs::write(temp_dir.path().join("good.rs"), r#"// MIT License
// Copyright (c) 2024 Test

fn main() {}
"#).unwrap();

        // 文件 2：没有许可证头
        fs::write(temp_dir.path().join("bad.rs"), r#"fn main() {}
"#).unwrap();

        let scanner = HeaderScanner::new(LicenseType::Mit);
        let report = scanner.scan(temp_dir.path()).unwrap();

        assert_eq!(report.scanned_files, 2);
        assert_eq!(report.files_with_header, 1);
        assert_eq!(report.files_missing_header, 1);
    }

    #[test]
    fn test_detect_license_from_header() {
        assert_eq!(
            HeaderScanner::detect_license_from_header("mit license\npermission is hereby granted"),
            "MIT"
        );
        assert_eq!(
            HeaderScanner::detect_license_from_header("apache license\nversion 2.0"),
            "Apache-2.0"
        );
        assert_eq!(
            HeaderScanner::detect_license_from_header("gnu general public license\nversion 3"),
            "GPL-3.0"
        );
    }
}
