use crate::headers::HeaderScanner;
use crate::models::LicenseType;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use walkdir::WalkDir;

pub fn run(path: PathBuf, license_id: String, dry_run: bool) -> Result<()> {
    let lt = LicenseType::from_str(&license_id);
    let spdx_id = lt.to_string();
    let header_line = format!("SPDX-License-Identifier: {}", spdx_id);

    let mut annotated = 0usize;
    let mut skipped = 0usize;
    let mut results: Vec<AnnotateResult> = Vec::new();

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

        // 检查是否已有 SPDX 标识
        if content.contains("SPDX-License-Identifier:") {
            skipped += 1;
            continue;
        }

        // 找到头部区域（注释块的开头）
        let comment_prefix = guess_comment_prefix(entry.path());
        let new_line = format!("{} {}", comment_prefix, header_line);
        let new_content = format!("{}\n{}", new_line, content);

        if dry_run {
            results.push(AnnotateResult {
                file: entry.path().strip_prefix(&path).unwrap_or(entry.path()).display().to_string(),
                action: "would_annotate".to_string(),
            });
        } else {
            std::fs::write(entry.path(), &new_content)
                .with_context(|| format!("Failed to write {}", entry.path().display()))?;
            results.push(AnnotateResult {
                file: entry.path().strip_prefix(&path).unwrap_or(entry.path()).display().to_string(),
                action: "annotated".to_string(),
            });
        }
        annotated += 1;
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct AnnotateOutput {
            spdx_identifier: String,
            annotated: usize,
            skipped: usize,
            dry_run: bool,
            files: Vec<AnnotateResult>,
        }
        output::json(&AnnotateOutput {
            spdx_identifier: spdx_id,
            annotated,
            skipped,
            dry_run,
            files: results,
        });
    } else {
        if dry_run {
            println!("{}", "═══ DRY RUN — no files modified ═══".yellow().bold());
            println!("  Would annotate {} files", annotated);
        } else {
            println!(
                "{} {}",
                "✓".green().bold(),
                format!("Annotated {} files with SPDX-License-Identifier: {}", annotated, spdx_id).bold()
            );
        }
        if skipped > 0 {
            println!("  {} Skipped {} files (already have SPDX identifier)", "ℹ".dimmed(), skipped);
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct AnnotateResult {
    file: String,
    action: String,
}

fn guess_comment_prefix(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs" | "go" | "c" | "cpp" | "h" | "hpp" | "java" | "kt" | "swift"
            | "js" | "ts" | "jsx" | "tsx" | "cs" | "scala" | "dart" | "php"
        ) => "//",
        Some("py" | "rb" | "pl" | "sh" | "bash" | "r" | "lua") => "#",
        Some("m" | "mm") => "//",
        _ => "//",
    }
}
