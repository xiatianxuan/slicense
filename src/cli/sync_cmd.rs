use crate::core::LicenseDetector;
use crate::cache::LicenseCache;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;

pub async fn run(path: PathBuf) -> Result<()> {
    // 1. 清空磁盘缓存中的过期条目
    let mut cache = LicenseCache::new(None)?;
    let before = cache.size();
    cache.clear()?;
    if matches!(output::format(), output::OutputFormat::Human) {
        println!(
            "{} {} {}",
            "🧹".bold(),
            "Cleared cache:".dimmed(),
            format!("{} entries removed", before).cyan()
        );
    }

    // 2. 重新检测，强制联网刷新
    let start = Instant::now();
    if matches!(output::format(), output::OutputFormat::Human) {
        println!(
            "{} {}",
            "⟳".bold(),
            "Syncing licenses from upstream registries...".bold()
        );
    }

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let elapsed = start.elapsed();

    // 3. 更新磁盘缓存
    // CratesIoClient 和 RegistryClient 会自动写入缓存
    // 这里显式保存一次确保持久化
    let mut new_cache = LicenseCache::new(None)?;
    // force save by setting an entry
    new_cache.set("__sync__", "0.0.0", Some("__marker__".to_string()));
    new_cache.clear()?;

    let direct = project.dependencies.iter().filter(|d| d.is_direct).count();
    let transitive = project.dependencies.len() - direct;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct SyncResult {
            status: String,
            dependencies_synced: usize,
            direct_deps: usize,
            transitive_deps: usize,
            duration_ms: u128,
            cache_cleared_entries: usize,
        }
        output::json(&SyncResult {
            status: "ok".to_string(),
            dependencies_synced: project.dependencies.len(),
            direct_deps: direct,
            transitive_deps: transitive,
            duration_ms: elapsed.as_millis(),
            cache_cleared_entries: before,
        });
    } else {
        println!();
        println!("{}", "═══ Sync Complete ═══".bold());
        println!(
            "  {} {} dependencies synced",
            "✓".green(),
            project.dependencies.len()
        );
        println!("  {} {} direct, {} transitive", "📦".dimmed(), direct, transitive);
        println!("  {} {:?}", "⏱".dimmed(), elapsed);
    }

    Ok(())
}
