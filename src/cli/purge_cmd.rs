use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(
    path: PathBuf,
    cache: bool,
    snapshots: bool,
    reports: bool,
    all: bool,
    dry_run: bool,
) -> Result<()> {
    let mut removed: Vec<RemovedItem> = Vec::new();

    if cache || all {
        if let Ok(mut c) = crate::cache::LicenseCache::new(None) {
            let size_before = c.size();
            if !dry_run {
                let _ = c.clear();
            }
            removed.push(RemovedItem {
                item: "License cache".to_string(),
                count: size_before,
                path: c.cache_path().display().to_string(),
            });
        }
    }

    if snapshots || all {
        let snapshot = path.join(".slicense-snapshot.json");
        if snapshot.exists() {
            if !dry_run {
                std::fs::remove_file(&snapshot).context("Failed to remove snapshot")?;
            }
            removed.push(RemovedItem {
                item: "Snapshot".to_string(),
                count: 1,
                path: snapshot.display().to_string(),
            });
        }
    }

    if reports || all {
        let patterns = ["licenses.csv", "report.md", "licenses.json", "ATTRIBUTIONS.md"];
        for name in &patterns {
            let p = path.join(name);
            if p.exists() {
                if !dry_run {
                    std::fs::remove_file(&p).context(format!("Failed to remove {}", p.display()))?;
                }
                removed.push(RemovedItem {
                    item: name.to_string(),
                    count: 1,
                    path: p.display().to_string(),
                });
            }
        }

        let web_files = ["dependency-graph.html", "licenses-archive"];
        for name in &web_files {
            let p = path.join(name);
            if p.exists() {
                if !dry_run {
                    if p.is_dir() {
                        std::fs::remove_dir_all(&p)?;
                    } else {
                        std::fs::remove_file(&p)?;
                    }
                }
                removed.push(RemovedItem {
                    item: name.to_string(),
                    count: 1,
                    path: p.display().to_string(),
                });
            }
        }
    }

    if all {
        for name in &[".slicense.lock", ".slicense-digest"] {
            let p = path.join(name);
            if p.exists() {
                if !dry_run {
                    std::fs::remove_file(&p)?;
                }
                removed.push(RemovedItem {
                    item: name.to_string(),
                    count: 1,
                    path: p.display().to_string(),
                });
            }
        }
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct PurgeOutput {
            dry_run: bool,
            removed: Vec<RemovedItem>,
        }
        output::json(&PurgeOutput { dry_run, removed });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!(
            "  {}  {}",
            "🧹".bold(),
            if dry_run { "[DRY RUN] Purge" } else { "Purge Complete" }
        );
        println!("{}", "════════════════════════════════════".bold());
        println!();

        if removed.is_empty() {
            println!("  {} Nothing to purge", "−".dimmed());
        } else {
            for item in &removed {
                println!(
                    "  {} {} → {}",
                    if dry_run { "−".dimmed() } else { "✓".green() },
                    item.item.bold(),
                    item.path.dimmed()
                );
            }
            println!();
            println!(
                "  {} {} item(s) {}",
                if dry_run { "Would remove" } else { "Removed" },
                removed.len().to_string().cyan().bold(),
                if dry_run { "(dry run)" } else { "" }
            );
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct RemovedItem {
    item: String,
    count: usize,
    path: String,
}
