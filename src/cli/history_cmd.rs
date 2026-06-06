use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

pub fn run(path: PathBuf, limit: Option<usize>) -> Result<()> {
    let limit = limit.unwrap_or(20);

    // 检查 git 仓库
    let git_dir = path.join(".git");
    if !git_dir.exists() {
        anyhow::bail!("Not a git repository — no history available");
    }

    // 获取涉及许可证文件的 commit
    let output = Command::new("git")
        .args(["log", "--oneline", &format!("-{}", limit),
            "--format=%H|%h|%ai|%s",
            "--", "LICENSE", "LICENSE.txt", "LICENSE.md", "COPYING",
            "Cargo.toml", "package.json", "go.mod", "pyproject.toml",
            "Cargo.lock", "package-lock.json", "yarn.lock"])
        .current_dir(&path)
        .output()
        .context("Failed to run git log")?;

    if !output.status.success() {
        anyhow::bail!("git log failed: {}", String::from_utf8_lossy(&output.stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();

    if matches!(crate::output::format(), crate::output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct HistoryEntry {
            hash: String,
            short_hash: String,
            date: String,
            message: String,
        }
        let entries: Vec<HistoryEntry> = lines.iter().filter_map(|line| {
            let parts: Vec<&str> = line.splitn(4, '|').collect();
            if parts.len() >= 4 {
                Some(HistoryEntry {
                    hash: parts[0].to_string(),
                    short_hash: parts[1].to_string(),
                    date: parts[2].to_string(),
                    message: parts[3].to_string(),
                })
            } else {
                None
            }
        }).collect();
        crate::output::json(&entries);
    } else {
        println!("{}", "══════════════════════════════════════════════".bold());
        println!("  {}  License Change History (git)", "📜".bold());
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();

        if lines.is_empty() {
            println!("  {} No license-related commits found", "−".dimmed());
            println!();
            println!("  {} Scanned: LICENSE, COPYING, Cargo.toml, package.json, go.mod", "Note:".dimmed());
        } else {
            println!("  {} most recent license-related commits:", lines.len());
            println!();

            for (_i, line) in lines.iter().enumerate() {
                let parts: Vec<&str> = line.splitn(4, '|').collect();
                if parts.len() < 4 {
                    continue;
                }
                let short = parts[1];
                let date = parts[2].trim();
                let msg = parts[3];

                let tag = get_change_type(msg);
                let tag_color = match tag {
                    "ADD" => tag.green(),
                    "DEL" => tag.red(),
                    "MOD" => tag.yellow(),
                    _ => tag.dimmed(),
                };

                println!(
                    "  {} {:8}  {}  {} {}",
                    tag_color,
                    short.bold(),
                    date.dimmed(),
                    msg,
                    format!("({})", tag).dimmed(),
                );
            }
        }
    }

    Ok(())
}

fn get_change_type(msg: &str) -> &'static str {
    let lower = msg.to_lowercase();
    if lower.contains("add") || lower.contains("creat") || lower.contains("new") {
        "ADD"
    } else if lower.contains("remov") || lower.contains("delet") || lower.contains("drop") {
        "DEL"
    } else if lower.contains("updat") || lower.contains("chang") || lower.contains("fix")
        || lower.contains("modif") || lower.contains("renew") || lower.contains("edit")
    {
        "MOD"
    } else {
        "UPD"
    }
}
