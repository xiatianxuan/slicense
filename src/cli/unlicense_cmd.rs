use crate::headers::HeaderScanner;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use walkdir::WalkDir;

pub fn run(path: PathBuf, dry_run: bool) -> Result<()> {
    let mut removed_license = false;
    let mut removed_headers = 0usize;
    let mut results: Vec<UnlicenseResult> = Vec::new();

    // 1. 删除 LICENSE 文件
    for name in &["LICENSE", "LICENSE.txt", "LICENSE.md", "License.txt", "COPYING", "COPYING.LESSER"] {
        let f = path.join(name);
        if f.exists() {
            if dry_run {
                results.push(UnlicenseResult {
                    file: f.display().to_string(),
                    action: "would_remove".to_string(),
                });
            } else {
                std::fs::remove_file(&f)
                    .with_context(|| format!("Failed to remove {}", f.display()))?;
                results.push(UnlicenseResult {
                    file: f.display().to_string(),
                    action: "removed".to_string(),
                });
            }
            removed_license = true;
        }
    }

    // 2. 移除源码文件中的许可证头部
    for entry in WalkDir::new(&path)
        .max_depth(10)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.starts_with('.') && name != "node_modules" && name != "target" && name != "vendor"
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        if !HeaderScanner::is_source_file(entry.path()) {
            continue;
        }

        let content = match std::fs::read_to_string(entry.path()) {
            Ok(c) => c,
            Err(_) => continue,
        };

        // 检查是否包含许可证头部（行数少于 20，包含 license/copyright/spdx）
        let lines: Vec<&str> = content.lines().collect();
        let header_end = lines.iter().take(20).position(|l| {
            let low = l.to_lowercase();
            !low.contains("license") && !low.contains("copyright") && !low.contains("spdx") && !l.trim().is_empty()
        }).unwrap_or(0);

        if header_end == 0 {
            continue;
        }

        // 跳过第一行如果包含 SPDX 或 license
        let mut new_content = String::new();
        let mut in_header = true;
        let mut header_lines = 0usize;

        for line in lines {
            let low = line.to_lowercase();
            if in_header && header_lines < 25 {
                if low.contains("license") || low.contains("copyright") || low.contains("spdx")
                    || low.starts_with("//") || low.starts_with("#") || low.starts_with("/*")
                    || low.starts_with(" *") || line.trim().is_empty()
                {
                    header_lines += 1;
                    continue;
                }
                in_header = false;
            }
            new_content.push_str(line);
            new_content.push('\n');
        }

        if new_content != content {
            if dry_run {
                results.push(UnlicenseResult {
                    file: entry.path().strip_prefix(&path).unwrap_or(entry.path()).display().to_string(),
                    action: "would_remove_header".to_string(),
                });
            } else {
                std::fs::write(entry.path(), &new_content)
                    .with_context(|| format!("Failed to write {}", entry.path().display()))?;
                results.push(UnlicenseResult {
                    file: entry.path().strip_prefix(&path).unwrap_or(entry.path()).display().to_string(),
                    action: "header_removed".to_string(),
                });
            }
            removed_headers += 1;
        }
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct UnlicenseOutput {
            license_file_removed: bool,
            source_headers_cleaned: usize,
            dry_run: bool,
            files: Vec<UnlicenseResult>,
        }
        output::json(&UnlicenseOutput {
            license_file_removed: removed_license,
            source_headers_cleaned: removed_headers,
            dry_run,
            files: results,
        });
    } else {
        if dry_run {
            println!("{}", "═══ DRY RUN — no files modified ═══".yellow().bold());
            if removed_license {
                println!("  {} Would remove LICENSE file", "→".yellow());
            }
            println!("  {} Would clean headers in {} source files", "→".yellow(), removed_headers);
        } else {
            if removed_license {
                println!("{} {}", "✓".green(), "License file removed".dimmed());
            }
            if removed_headers > 0 {
                println!("{} {}", "✓".green(), format!("Cleaned headers from {} source files", removed_headers));
            }
            if !removed_license && removed_headers == 0 {
                println!("{}", "No license declarations found.".dimmed());
            }
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct UnlicenseResult {
    file: String,
    action: String,
}
