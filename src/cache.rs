use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub license: Option<String>,
    pub timestamp: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LicenseCache {
    entries: HashMap<String, CacheEntry>,
    cache_path: PathBuf,
}

impl LicenseCache {
    pub fn new(cache_dir: Option<&Path>) -> Result<Self> {
        let cache_dir = match cache_dir {
            Some(p) => p.to_path_buf(),
            None => {
                let base = dirs::cache_dir()
                    .context("Cannot determine cache directory. Use --cache-dir to specify one.")?;
                base.join("slicense")
            }
        };

        fs::create_dir_all(&cache_dir)
            .context("Failed to create cache directory")?;

        let cache_path = cache_dir.join("license_cache.json");
        let entries = if cache_path.exists() {
            let content = fs::read_to_string(&cache_path)
                .context("Failed to read cache file")?;
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            HashMap::new()
        };

        Ok(Self {
            entries,
            cache_path,
        })
    }

    pub fn get(&self, name: &str, version: &str) -> Option<Option<String>> {
        let key = format!("{}:{}", name, version);
        let entry = self.entries.get(&key)?;
        // 检查缓存是否过期（7天）
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let elapsed = now.saturating_sub(entry.timestamp);
        if elapsed > 7 * 24 * 3600 {
            None // 过期
        } else {
            Some(entry.license.clone())
        }
    }

    pub fn set(&mut self, name: &str, version: &str, license: Option<String>) {
        let key = format!("{}:{}", name, version);
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        self.entries.insert(key, CacheEntry {
            license,
            timestamp: now,
        });
    }

    pub fn save(&self) -> Result<()> {
        let content = serde_json::to_string_pretty(&self.entries)
            .context("Failed to serialize cache")?;
        fs::write(&self.cache_path, content)
            .context("Failed to write cache file")?;
        Ok(())
    }

    pub fn cleanup(&mut self) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.entries.retain(|_, entry| {
            now.saturating_sub(entry.timestamp) <= 7 * 24 * 3600
        });
    }

    pub fn clear(&mut self) -> Result<()> {
        self.entries.clear();
        self.save()?;
        Ok(())
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// 获取缓存文件路径
    pub fn cache_path(&self) -> &std::path::Path {
        &self.cache_path
    }

    /// 获取缓存文件大小（字节）
    pub fn file_size(&self) -> u64 {
        std::fs::metadata(&self.cache_path)
            .map(|m| m.len())
            .unwrap_or(0)
    }

    /// 获取所有缓存条目
    pub fn entries(&self) -> &std::collections::HashMap<String, CacheEntry> {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_cache_set_and_get() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        cache.set("serde", "1.0.0", Some("MIT".to_string()));
        let result = cache.get("serde", "1.0.0");
        assert_eq!(result, Some(Some("MIT".to_string())));
    }

    #[test]
    fn test_cache_miss() {
        let temp_dir = TempDir::new().unwrap();
        let cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        let result = cache.get("nonexistent", "1.0.0");
        assert!(result.is_none());
    }

    #[test]
    fn test_cache_save_and_load() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_path_buf();

        {
            let mut cache = LicenseCache::new(Some(&path)).unwrap();
            cache.set("tokio", "1.0.0", Some("MIT".to_string()));
            cache.save().unwrap();
        }

        let cache = LicenseCache::new(Some(&path)).unwrap();
        let result = cache.get("tokio", "1.0.0");
        assert_eq!(result, Some(Some("MIT".to_string())));
    }

    #[test]
    fn test_cache_clear() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = LicenseCache::new(Some(temp_dir.path())).unwrap();

        cache.set("serde", "1.0.0", Some("MIT".to_string()));
        assert_eq!(cache.size(), 1);

        cache.clear().unwrap();
        assert_eq!(cache.size(), 0);
    }
}