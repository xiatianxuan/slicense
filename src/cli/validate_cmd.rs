use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(path: PathBuf) -> Result<()> {
    // 查找 LICENSE 文件
    let license_path = find_license_file(&path)?;
    let file_content = std::fs::read_to_string(&license_path)
        .context(format!("Failed to read {}", license_path.display()))?;

    // 检测项目许可证类型
    let project_license = detect_project_license(&path)?;

    // 获取 SPDX 标准模板
    let canonical = crate::core::LicenseGenerator::get_template(&project_license);

    // 归一化比较
    let file_normalized = normalize_text(&file_content);
    let canonical_normalized = normalize_text(canonical);

    let similarity = compute_similarity(&file_normalized, &canonical_normalized);
    let passed = similarity >= 0.85;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ValidateOutput {
            passed: bool,
            license: String,
            file: String,
            similarity: f64,
            message: String,
        }
        output::json(&ValidateOutput {
            passed,
            license: project_license.to_string(),
            file: license_path.display().to_string(),
            similarity,
            message: format!(
                "{}",
                if passed {
                    "LICENSE matches SPDX standard"
                } else {
                    "LICENSE deviates from SPDX standard"
                }
            ),
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Validation", if passed { "✓".green() } else { "✗".red() }.bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  File:     {}", license_path.display());
        println!("  License:  {}", project_license.to_string().cyan());
        println!("  Match:    {:.1}%", similarity * 100.0);
        println!();

        if passed {
            println!(
                "  {}  LICENSE file matches the SPDX standard for {}",
                "✓".green().bold(),
                project_license.to_string().bold()
            );
        } else {
            println!(
                "  {}  LICENSE file does NOT match the SPDX standard for {}",
                "✗".red().bold(),
                project_license.to_string().bold()
            );
            println!();
            println!("  {}", "Possible issues:".yellow());
            println!("    • The file may have been manually edited");
            println!("    • The copyright notice may use non-standard format");
            println!("    • Extra content may have been added or removed");
        }
    }

    if !passed {
        std::process::exit(1);
    }

    Ok(())
}

/// 查找项目中的 LICENSE 文件
fn find_license_file(path: &std::path::Path) -> Result<PathBuf> {
    let candidates = ["LICENSE", "LICENSE.txt", "LICENSE.md", "LICENCE",
                       "LICENCE.txt", "COPYING", "COPYING.txt", "COPYRIGHT"];
    for name in &candidates {
        let candidate = path.join(name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    anyhow::bail!("No LICENSE file found in {}", path.display());
}

/// 检测项目的许可证类型
fn detect_project_license(path: &std::path::Path) -> Result<crate::models::LicenseType> {
    // 尝试从 Cargo.toml 读取 license 字段
    let cargo_path = path.join("Cargo.toml");
    if cargo_path.exists() {
        let content = std::fs::read_to_string(&cargo_path)?;
        if let Some(line) = content.lines().find(|l| l.trim().starts_with("license")) {
            if let Some(val) = line.split('=').nth(1) {
                let cleaned = val.trim().trim_matches('"').trim_matches('\'');
                if !cleaned.is_empty() {
                    return Ok(crate::models::LicenseType::from_str(cleaned));
                }
            }
        }
    }

    // 尝试从 package.json 读取
    let pkg_path = path.join("package.json");
    if pkg_path.exists() {
        let content = std::fs::read_to_string(&pkg_path)?;
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(lic) = parsed.get("license").and_then(|v| v.as_str()) {
                return Ok(crate::models::LicenseType::from_str(lic));
            }
        }
    }

    // 回退：通过内容检测
    let license_path = find_license_file(path)?;
    let content = std::fs::read_to_string(&license_path)?;
    let content_upper = content.to_uppercase();

    if content_upper.contains("MIT LICENSE") || content_upper.contains("PERMISSION IS HEREBY GRANTED") {
        return Ok(crate::models::LicenseType::Mit);
    }
    if content_upper.contains("APACHE LICENSE") && content_upper.contains("VERSION 2.0") {
        return Ok(crate::models::LicenseType::Apache2);
    }
    if content_upper.contains("GNU GENERAL PUBLIC LICENSE") && content_upper.contains("VERSION 3") {
        return Ok(crate::models::LicenseType::Gpl3);
    }
    if content_upper.contains("GNU GENERAL PUBLIC LICENSE") && content_upper.contains("VERSION 2") {
        return Ok(crate::models::LicenseType::Gpl2);
    }
    if content_upper.contains("GNU LESSER GENERAL PUBLIC LICENSE") {
        return Ok(crate::models::LicenseType::Lgpl3);
    }
    if content_upper.contains("BSD 2-CLAUSE") || content_upper.contains("BSD 2 CLAUSE") {
        return Ok(crate::models::LicenseType::Bsd2);
    }
    if content_upper.contains("BSD 3-CLAUSE") || content_upper.contains("BSD 3 CLAUSE") {
        return Ok(crate::models::LicenseType::Bsd3);
    }
    if content_upper.contains("MOZILLA PUBLIC LICENSE") {
        return Ok(crate::models::LicenseType::Mpl2);
    }
    if content_upper.contains("UNLICENSE") || content_upper.contains("PUBLIC DOMAIN") {
        return Ok(crate::models::LicenseType::Unlicense);
    }

    anyhow::bail!("Could not detect license type from project files")
}

/// 归一化许可证文本：去除版权行、空白标准化
fn normalize_text(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| {
            !l.is_empty()
                && !l.to_uppercase().contains("COPYRIGHT (C)")
                && !l.to_uppercase().contains("COPYRIGHT (C)")
                && !l.to_uppercase().contains("COPYRIGHT ©")
                && !l.starts_with("Copyright (c)")
                && !l.starts_with("Copyright (C)")
                && !l.starts_with("copyright (c)")
                && !l.starts_with("SPDX-License-Identifier")
        })
        .map(|l| {
            l.replace("{{year}}", "")
                .replace("{{author}}", "")
                .replace("{{project}}", "")
                .replace("{{organization}}", "")
                .replace("{{email}}", "")
                .replace("{{url}}", "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// 计算两组文本的相似度 (0.0 ~ 1.0)
fn compute_similarity(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    // Jaccard 相似度：交集 / 并集
    let set_a: std::collections::HashSet<&str> = a.iter().map(|s| s.as_str()).collect();
    let set_b: std::collections::HashSet<&str> = b.iter().map(|s| s.as_str()).collect();

    let intersection = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();

    if union == 0 {
        return 0.0;
    }

    intersection as f64 / union as f64
}
