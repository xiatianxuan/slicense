use crate::core::LicenseDetector;
use crate::headers::HeaderScanner;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut items: Vec<TodoItem> = Vec::new();

    // 1. 缺失 LICENSE 文件
    if !path.join("LICENSE").exists() && !path.join("LICENSE.txt").exists() {
        items.push(TodoItem {
            severity: "high".to_string(),
            category: "license-file".to_string(),
            message: "Project is missing a LICENSE file".to_string(),
            suggestion: "Run 'slicense generate --license <type> --author <name>'".to_string(),
        });
    }

    // 2. 缺失许可证的依赖
    let unknown_lic = project.dependencies.iter().filter(|d| d.license.is_none()).count();
    if unknown_lic > 0 {
        items.push(TodoItem {
            severity: "medium".to_string(),
            category: "unknown-license".to_string(),
            message: format!("{} dependency(ies) with unknown license", unknown_lic),
            suggestion: "Run 'slicense detect' to identify and investigate".to_string(),
        });
    }

    // 3. 包含 copyleft 依赖
    let copyleft_deps: Vec<_> = project.dependencies.iter()
        .filter(|d| d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false))
        .collect();
    if !copyleft_deps.is_empty() {
        let names: Vec<_> = copyleft_deps.iter().map(|d| d.name.clone()).collect();
        items.push(TodoItem {
            severity: "medium".to_string(),
            category: "copyleft".to_string(),
            message: format!("{} copyleft dependency(ies): {}", copyleft_deps.len(), names.join(", ")),
            suggestion: "Review compatibility with your project license".to_string(),
        });
    }

    // 4. 源文件缺失许可证头
    let scanner = HeaderScanner::new(project.license.clone().unwrap_or(crate::models::LicenseType::Mit));
    let report = scanner.scan(&path)?;
    let missing_headers = report.files_missing_header;
    if missing_headers > 0 {
        items.push(TodoItem {
            severity: "low".to_string(),
            category: "header".to_string(),
            message: format!("{} source file(s) missing license header", missing_headers),
            suggestion: "Run 'slicense annotate <license>' to add SPDX headers".to_string(),
        });
    }

    // 5. 缺少 NOTICE/THIRD-PARTY 文件
    if !path.join("NOTICE").exists() && !path.join("THIRD-PARTY").exists() {
        if !copyleft_deps.is_empty() || project.dependencies.len() > 10 {
            items.push(TodoItem {
                severity: "low".to_string(),
                category: "attribution".to_string(),
                message: "No NOTICE or THIRD-PARTY attribution file".to_string(),
                suggestion: "Run 'slicense notice' or 'slicense export' to generate".to_string(),
            });
        }
    }

    // 6. 没有 slicense 配置
    if !path.join(".slicense.toml").exists() {
        items.push(TodoItem {
            severity: "info".to_string(),
            category: "config".to_string(),
            message: "No .slicense.toml configuration file".to_string(),
            suggestion: "Run 'slicense config init' to create one".to_string(),
        });
    }

    // 7. 没有锁定文件
    if !path.join(".slicense.lock").exists() {
        items.push(TodoItem {
            severity: "info".to_string(),
            category: "lockfile".to_string(),
            message: "No .slicense.lock file".to_string(),
            suggestion: "Run 'slicense lock' to freeze license state for CI".to_string(),
        });
    }

    // 8. 快照文件过旧
    let snapshot_path = path.join(".slicense-snapshot.json");
    if snapshot_path.exists() {
        let metadata = std::fs::metadata(&snapshot_path)?;
        if let Ok(modified) = metadata.modified() {
            let age = std::time::SystemTime::now().duration_since(modified).unwrap_or_default();
            if age.as_secs() > 30 * 24 * 3600 {
                items.push(TodoItem {
                    severity: "low".to_string(),
                    category: "snapshot".to_string(),
                    message: "License snapshot is older than 30 days".to_string(),
                    suggestion: "Run 'slicense audit --save' to refresh".to_string(),
                });
            }
        }
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct TodoOutput {
            total: usize,
            high: usize,
            medium: usize,
            low: usize,
            info: usize,
            items: Vec<TodoItem>,
        }
        output::json(&TodoOutput {
            total: items.len(),
            high: items.iter().filter(|i| i.severity == "high").count(),
            medium: items.iter().filter(|i| i.severity == "medium").count(),
            low: items.iter().filter(|i| i.severity == "low").count(),
            info: items.iter().filter(|i| i.severity == "info").count(),
            items,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Health Checklist", "📝".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();

        if items.is_empty() {
            println!("  {} All checks passed — your project is in great shape!", "✓".green().bold());
        } else {
            for item in &items {
                let icon = match item.severity.as_str() {
                    "high" => "✗".red(),
                    "medium" => "⚠".yellow(),
                    "low" => "−".dimmed(),
                    _ => "ℹ".blue(),
                };
                let label = match item.severity.as_str() {
                    "high" => "HIGH".red().bold(),
                    "medium" => "MED ".yellow().bold(),
                    "low" => "LOW ".dimmed(),
                    _ => "INFO".blue(),
                };
                println!("  {} {}  {}", icon, label, item.message);
                println!("       {} {}", "→".dimmed(), item.suggestion.dimmed());
            }

            println!();
            let high = items.iter().filter(|i| i.severity == "high").count();
            let med = items.iter().filter(|i| i.severity == "medium").count();
            let low = items.iter().filter(|i| i.severity == "low").count();
            let info = items.iter().filter(|i| i.severity == "info").count();

            print!("  Summary: ");
            if high > 0 { print!("{} high ", high.to_string().red().bold()); }
            if med > 0 { print!("{} med ", med.to_string().yellow().bold()); }
            if low > 0 { print!("{} low ", low.to_string().dimmed()); }
            if info > 0 { print!("{} info", info.to_string().blue()); }
            println!();
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct TodoItem {
    severity: String,
    category: String,
    message: String,
    suggestion: String,
}
