use crate::cache::LicenseCache;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::time::{SystemTime, UNIX_EPOCH};

use super::CacheAction;

pub async fn run(action: CacheAction) -> Result<()> {
    match action {
        CacheAction::Clear => run_clear().await,
        CacheAction::Stats => run_stats().await,
    }
}

async fn run_clear() -> Result<()> {
    let mut cache = LicenseCache::new(None)?;
    let before = cache.size();
    cache.clear()?;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct ClearResult {
            cleared_entries: usize,
            status: String,
        }
        output::json(&ClearResult {
            cleared_entries: before,
            status: "ok".to_string(),
        });
    } else {
        println!(
            "{} {} {}",
            "✓".green().bold(),
            "Cache cleared.".bold(),
            format!("(removed {} entries)", before).dimmed()
        );
    }
    Ok(())
}

async fn run_stats() -> Result<()> {
    let cache = LicenseCache::new(None)?;
    let size = cache.size();
    let file_size = cache.file_size();
    let cache_path = cache.cache_path().to_path_buf();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct CacheStats {
            entries: usize,
            file_size_bytes: u64,
            cache_path: String,
            oldest_entry: String,
            newest_entry: String,
        }

        let (oldest, newest) = entry_ages(&cache);

        output::json(&CacheStats {
            entries: size,
            file_size_bytes: file_size,
            cache_path: cache_path.display().to_string(),
            oldest_entry: oldest,
            newest_entry: newest,
        });
    } else {
        let (oldest, newest) = entry_ages(&cache);

        println!("{}", "┌─ License Cache Stats ─────────────".bold());
        println!("│ {}", "Entries:".bold());
        println!("│   Total:   {}", size.to_string().cyan().bold());
        println!(
            "│   Size:    {}",
            human_size(file_size).dimmed()
        );
        println!(
            "│   Path:    {}",
            cache_path.display().to_string().dimmed()
        );

        if size > 0 {
            println!("│ {}", "Age:".bold());
            println!("│   Oldest:  {}", oldest.dimmed());
            println!("│   Newest:  {}", newest.dimmed());
        }
        println!("{}", "└──────────────────────────────────".dimmed());
    }
    Ok(())
}

fn entry_ages(cache: &LicenseCache) -> (String, String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut oldest_ts = u64::MAX;
    let mut newest_ts: u64 = 0;

    for entry in cache.entries().values() {
        if entry.timestamp < oldest_ts {
            oldest_ts = entry.timestamp;
        }
        if entry.timestamp > newest_ts {
            newest_ts = entry.timestamp;
        }
    }

    if oldest_ts == u64::MAX {
        ("N/A".to_string(), "N/A".to_string())
    } else {
        let oldest_age = now.saturating_sub(oldest_ts);
        let newest_age = now.saturating_sub(newest_ts);
        (format_age(oldest_age), format_age(newest_age))
    }
}

fn format_age(secs: u64) -> String {
    if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86400)
    }
}

fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
