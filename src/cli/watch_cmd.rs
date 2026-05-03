use crate::config::SlicenseConfig;
use crate::watch::FileWatcher;
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;
    let watcher = FileWatcher::new(path, config);
    watcher.watch()
}
