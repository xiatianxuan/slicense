use crate::core::LicenseDetector;
use crate::core::generator::LicenseGenerator;
use crate::headers::HeaderScanner;
use crate::models::LicenseType;
use anyhow::{Context, Result};
use colored::Colorize;
use std::path::PathBuf;
use walkdir::WalkDir;

pub async fn run(
    path: PathBuf,
    target_license: String,
    author: Option<String>,
    year: Option<String>,
    dry_run: bool,
) -> Result<()> {
    let lt = LicenseType::from_str(&target_license);

    // 1. 检测项目信息
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;
    let current_license = project.license.as_ref().map(|l| l.to_string());
    let author = author.unwrap_or_else(|| "Unknown Author".to_string());

    if dry_run {
        println!("{}", "═══ DRY RUN — no files will be modified ═══".yellow().bold());
    }

    println!(
        "{} {} → {}",
        "Migrating license:".bold(),
        current_license.as_deref().unwrap_or("UNKNOWN").red(),
        lt.to_string().green()
    );

    // 2. 更新 LICENSE 文件
    update_license_file(&path, &lt, &author, year.as_deref(), dry_run)?;

    // 3. 更新源码头文件
    update_source_headers(&path, &lt, dry_run)?;

    // 4. 更新 NOTICE/THIRD-PARTY 文件（如果存在）
    update_notice_file(&path, dry_run)?;

    if !dry_run {
        println!(
            "{} {}",
            "✓".green().bold(),
            format!("Migration to {} complete.", lt).bold()
        );
    } else {
        println!(
            "{}",
            "Dry run complete — no files modified.".yellow()
        );
    }

    Ok(())
}

fn update_license_file(
    path: &PathBuf,
    license: &LicenseType,
    author: &str,
    year: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    let license_path = path.join("LICENSE");
    let license_path_txt = path.join("LICENSE.txt");

    let target = if license_path.exists() {
        license_path
    } else if license_path_txt.exists() {
        license_path_txt
    } else {
        license_path // 默认路径，不存在也会写入
    };

    let license_id = license.to_string();
    let generator = LicenseGenerator::new();
    let content = generator.render(&license_id, author, year, None)?;

    if dry_run {
        println!("  {} {}", "→".yellow(), format!("Would update {}", target.display()).bold());
        println!("    New license: {} — {} bytes", license_id.green(), content.len());
    } else {
        std::fs::write(&target, &content)
            .with_context(|| format!("Failed to write {}", target.display()))?;
        println!(
            "  {} {}",
            "✓".green(),
            format!("Updated {}", target.display()).dimmed()
        );
    }

    Ok(())
}

fn update_source_headers(
    path: &PathBuf,
    new_license: &LicenseType,
    dry_run: bool,
) -> Result<()> {
    let header = generate_header(new_license);
    let scanner = HeaderScanner::new(new_license.clone());
    let _report = scanner.scan(path)?;

    let mut updated = 0usize;
    let mut skipped = 0usize;

    for entry in WalkDir::new(path)
        .max_depth(10)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.path_is_symlink() {
                return false;
            }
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

        // 检测是否有旧头部
        let lower = content.to_lowercase();
        let has_old_header = lower.contains("license")
            || lower.contains("copyright")
            || lower.starts_with("// ")
            || lower.starts_with("# ")
            || lower.starts_with("/*");

        if !has_old_header {
            skipped += 1;
            continue;
        }

        // 替换头部：将文件头部的 1-20 行替换为新头部
        let lines: Vec<&str> = content.lines().collect();
        let header_lines: Vec<&str> = header.lines().collect();

        // 找到头部结束位置（遇到空行或非注释行）
        let mut header_end = 0;
        for (i, line) in lines.iter().enumerate() {
            if i >= 25 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() && i > 0 {
                header_end = i + 1;
                break;
            }
            header_end = i + 1;
        }

        // 构建新内容
        let mut new_content = String::new();
        for line in &header_lines {
            let comment = match guess_comment_style(entry.path()) {
                CommentStyle::Line => format!("//{}", line),
                CommentStyle::Hash => format!("#{}", line),
            };
            new_content.push_str(&comment);
            new_content.push('\n');
        }
        new_content.push('\n');
        // 添加剩余内容（跳过旧头部行数）
        for line in lines.iter().skip(header_end) {
            new_content.push_str(line);
            new_content.push('\n');
        }

        if dry_run {
            println!(
                "  {} {} (would update header: {} lines → {})",
                "→".yellow(),
                entry.path().display(),
                header_end,
                header_lines.len()
            );
        } else {
            std::fs::write(entry.path(), &new_content)
                .with_context(|| format!("Failed to write {}", entry.path().display()))?;
            updated += 1;
        }
    }

    if dry_run {
        println!("  Would update headers in {} source files ({} skipped)", updated + skipped, skipped);
    } else {
        println!("  {} Updated headers in {} source files", "✓".green(), updated);
        if skipped > 0 {
            println!("  {} Skipped {} files (no license header found)", "ℹ".dimmed(), skipped);
        }
    }

    Ok(())
}

fn update_notice_file(path: &PathBuf, dry_run: bool) -> Result<()> {
    let notice_path = path.join("NOTICE");
    let third_party_path = path.join("THIRD-PARTY");

    for target in [notice_path, third_party_path] {
        if target.exists() && !dry_run {
            // 追加迁移记录
            let mut content = std::fs::read_to_string(&target)
                .unwrap_or_default();
            content.push_str(&format!(
                "\n[License Migration]\nDate: {}\nPrevious license migrated to new license.\n---\n",
                chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
            ));
            std::fs::write(&target, &content)?;
            println!("  {} Updated {}", "✓".green(), target.display());
        } else if target.exists() && dry_run {
            println!("  {} Would update {}", "→".yellow(), target.display());
        }
    }

    Ok(())
}

fn generate_header(license: &LicenseType) -> String {
    let year = chrono::Utc::now().format("%Y").to_string();
    match license {
        LicenseType::Mit => format!(
            "MIT License\n\nCopyright (c) {}",
            year
        ),
        LicenseType::Apache2 => format!(
            "Licensed under the Apache License, Version 2.0 (the \"License\").\n\
             You may obtain a copy of the License at\n\
                 http://www.apache.org/licenses/LICENSE-2.0"
        ),
        LicenseType::Gpl3 => format!(
            "This file is part of the project.\n\n\
             This program is free software: you can redistribute it and/or modify\n\
             it under the terms of the GNU General Public License as published by\n\
             the Free Software Foundation, either version 3 of the License."
        ),
        LicenseType::Agpl3 => format!(
            "This program is free software: you can redistribute it and/or modify\n\
             it under the terms of the GNU Affero General Public License as published by\n\
             the Free Software Foundation, either version 3 of the License."
        ),
        _ => format!(
            "Licensed under the {} License.",
            license
        ),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CommentStyle {
    Line,   // //
    Hash,   // #
}

fn guess_comment_style(path: &std::path::Path) -> CommentStyle {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs" | "go" | "c" | "cpp" | "h" | "hpp" | "java" | "kt" | "swift" | "js" | "ts" | "tsx" | "jsx") => CommentStyle::Line,
        Some("py" | "rb" | "pl" | "sh" | "bash" | "yaml" | "yml" | "toml") => CommentStyle::Hash,
        _ => CommentStyle::Line,
    }
}
