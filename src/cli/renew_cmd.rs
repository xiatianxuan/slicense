use crate::headers::HeaderScanner;
use crate::output;
use anyhow::{Context, Result};
use chrono::Datelike;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(path: PathBuf, year: Option<String>, dry_run: bool) -> Result<()> {
    let current_year = chrono::Utc::now().year().to_string();
    let target_year = year.unwrap_or_else(|| current_year.clone());

    if matches!(output::format(), output::OutputFormat::Json) {
        // JSON 模式稍后输出
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!(
            "  {}  {}",
            "📅".bold(),
            if dry_run { "[DRY RUN] " } else { "" }
        );
        println!("  Target year: {}", target_year.cyan().bold());
        if dry_run {
            println!("  {}", "(no files will be modified)".dimmed());
        }
        println!("{}", "════════════════════════════════════".bold());
        println!();
    }

    let mut results = RenewResults {
        license_file_updated: false,
        source_files_updated: 0,
        total_copyright_lines: 0,
        files: Vec::new(),
    };

    // 1. 更新 LICENSE 文件中的版权年份
    if let Some(lic_path) = find_license_file(&path) {
        let content = std::fs::read_to_string(&lic_path)
            .context(format!("Failed to read {}", lic_path.display()))?;
        let updated = update_copyright_year(&content, &target_year);
        if updated != content {
            results.license_file_updated = true;
            if !dry_run {
                std::fs::write(&lic_path, &updated)
                    .context(format!("Failed to write {}", lic_path.display()))?;
            }
            if !matches!(output::format(), output::OutputFormat::Json) {
                println!("  {} Updated copyright year in {}", "✓".green().bold(), lic_path.display());
            }
        }
    }

    // 2. 扫描源文件并更新头部版权年份
    let _scanner = HeaderScanner::new(crate::models::LicenseType::Mit);
    let source_files = find_source_files(&path);

    for file_path in &source_files {
        let content = match std::fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if !contains_copyright(&content) {
            continue;
        }

        let updated = update_copyright_year(&content, &target_year);
        if updated != content {
            results.source_files_updated += 1;
            results.files.push(file_path.strip_prefix(&path)
                .unwrap_or(file_path)
                .display()
                .to_string());

            let copyright_lines = count_copyright_lines(&content, &updated);
            results.total_copyright_lines += copyright_lines;

            if !dry_run {
                std::fs::write(file_path, &updated)
                    .context(format!("Failed to write {}", file_path.display()))?;
            }
        }
    }

    // 输出
    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct Output {
            license_file_updated: bool,
            source_files_updated: usize,
            total_copyright_lines: usize,
            target_year: String,
            dry_run: bool,
            files: Vec<String>,
        }
        output::json(&Output {
            license_file_updated: results.license_file_updated,
            source_files_updated: results.source_files_updated,
            total_copyright_lines: results.total_copyright_lines,
            target_year,
            dry_run,
            files: results.files,
        });
    } else {
        println!();
        if results.license_file_updated || results.source_files_updated > 0 {
            println!("  {} Renew complete!", "✓".green().bold());
            if results.license_file_updated {
                println!("    • LICENSE file copyright year updated");
            }
            let mode = if dry_run { " (dry run)" } else { "" };
            println!("    • {} source file(s) updated{}", results.source_files_updated, mode);
            if !results.files.is_empty() {
                println!();
                println!("  {} Files affected:", "Files:".bold());
                for f in &results.files {
                    println!("    • {}", f);
                }
            }
        } else {
            println!("  {} No copyright lines needed updating", "−".dimmed());
            println!("  (files already use year {} or have no copyright notice)", target_year.cyan());
        }
    }

    Ok(())
}

struct RenewResults {
    license_file_updated: bool,
    source_files_updated: usize,
    total_copyright_lines: usize,
    files: Vec<String>,
}

/// 查找 LICENSE 文件
fn find_license_file(path: &std::path::Path) -> Option<PathBuf> {
    let candidates = ["LICENSE", "LICENSE.txt", "LICENSE.md", "COPYING", "COPYRIGHT"];
    for name in &candidates {
        let candidate = path.join(name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

/// 递归查找源文件
fn find_source_files(path: &std::path::Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
        if !dir.is_dir() {
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if !name.starts_with('.') && name != "node_modules" && name != "target" && name != "vendor" {
                    stack.push(p);
                }
            } else if HeaderScanner::is_source_file(&p) {
                files.push(p);
            }
        }
    }

    files
}

/// 检查文本是否包含版权声明
fn contains_copyright(text: &str) -> bool {
    text.contains("Copyright") || text.contains("copyright")
        || text.contains("Copyright (c)") || text.contains("Copyright (C)")
        || text.contains("SPDX-License-Identifier")
}

/// 更新文本中的版权年份
fn update_copyright_year(text: &str, target_year: &str) -> String {
    let mut result = String::with_capacity(text.len());

    for line in text.lines() {
        let trimmed = line.trim();
        if is_copyright_line(trimmed) {
            let updated = update_line_year(trimmed, target_year);
            // 保留缩进
            let indent = &line[..line.len() - line.trim_start().len()];
            result.push_str(&format!("{}{}\n", indent, updated));
        } else {
            result.push_str(line);
            result.push('\n');
        }
    }

    result
}

/// 判断是否为版权行
fn is_copyright_line(line: &str) -> bool {
    let upper = line.to_uppercase();
    upper.contains("COPYRIGHT") || upper.contains("SPDX-LICENSE-IDENTIFIER")
}

/// 更新单行中的年份
fn update_line_year(line: &str, target_year: &str) -> String {
    // 处理 "Copyright (c) 2020 Author" → "Copyright (c) 2020-2026 Author"
    // 或 "Copyright (c) 2020-2025 Author" → "Copyright (c) 2020-2026 Author"
    let re = regex::Regex::new(r"(20\d{2})(?:-20\d{2})?").unwrap();
    let result = re.replace(line, |caps: &regex::Captures| {
        let first_year = &caps[1];
        format!("{}-{}", first_year, target_year)
    });

    // 如果 reg ex 没有匹配（例如年份已是最新年份），添加年份范围
    let result_str = result.to_string();
    if result_str == line {
        // 尝试插入年份
        if let Some(pos) = line.find("Copyright") {
            let after = &line[pos..];
            if let Some(year_pos) = after.find(|c: char| c.is_ascii_digit() && c >= '2') {
                let abs_pos = pos + year_pos;
                let year_str: String = after[year_pos..].chars().take(4).collect();
                if year_str.len() == 4 && year_str.chars().all(|c| c.is_ascii_digit()) {
                    let year: i32 = year_str.parse().unwrap_or(0);
                    let target: i32 = target_year.parse().unwrap_or(0);
                    if target > 0 && year > 0 && target > year {
                        return format!("{}{}-{}", &line[..abs_pos + 4], year_str, target_year);
                    }
                }
            }
        }
    }

    result_str
}

/// 统计更新的版权行数
fn count_copyright_lines(old: &str, new: &str) -> usize {
    let old_count = old.lines().filter(|l| is_copyright_line(l.trim())).count();
    let new_count = new.lines().filter(|l| is_copyright_line(l.trim())).count();
    new_count.max(old_count) - old_count.min(new_count)
}
