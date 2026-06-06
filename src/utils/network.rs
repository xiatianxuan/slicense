use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

use crate::cache::LicenseCache;

const CRATES_IO_API: &str = "https://crates.io/api/v1";
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024; // 2MB

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct CrateResponse {
    #[serde(rename = "crate")]
    crate_info: CrateInfo,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct CrateInfo {
    max_version: String,
}

#[derive(Debug, Deserialize)]
struct VersionResponse {
    version: VersionInfo,
}

#[derive(Debug, Deserialize)]
struct VersionInfo {
    license: Option<String>,
    #[allow(dead_code)]
    repository: Option<String>,
}

pub struct CratesIoClient {
    client: Client,
    cache: HashMap<String, Option<String>>,
    persistent_cache: Option<LicenseCache>,
}

impl CratesIoClient {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("slicense/0.1.0")
            .build()
            .context("Failed to create HTTP client")?;

        let persistent_cache = LicenseCache::new(None).ok();

        Ok(Self {
            client,
            cache: HashMap::new(),
            persistent_cache,
        })
    }

    pub async fn get_license(&mut self, name: &str, version: &str) -> Result<Option<String>> {
        let cache_key = format!("{}:{}", name, version);

        // Check in-memory cache
        if let Some(cached) = self.cache.get(&cache_key) {
            return Ok(cached.clone());
        }

        // Check persistent cache
        if let Some(ref pc) = self.persistent_cache {
            if let Some(cached) = pc.get(name, version) {
                self.cache.insert(cache_key, cached.clone());
                return Ok(cached);
            }
        }

        // Offline mode: stop here, no network requests
        if crate::output::is_offline() {
            self.cache.insert(cache_key, None);
            return Ok(None);
        }

        let url = format!("{}/crates/{}/{}", CRATES_IO_API, name, version);
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch crate info")?;

        if !response.status().is_success() {
            self.cache.insert(cache_key, None);
            return Ok(None);
        }

        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            self.cache.insert(cache_key, None);
            return Ok(None);
        }
        let version_response: VersionResponse = serde_json::from_slice(&bytes)
            .context("Failed to parse response")?;

        let license = version_response.version.license;

        // Update both caches
        self.cache.insert(cache_key, license.clone());
        if let Some(ref mut pc) = self.persistent_cache {
            pc.set(name, version, license.clone());
            let _ = pc.save();
        }

        Ok(license)
    }

    pub async fn get_latest_version(&self, name: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            return Ok(None);
        }
        let url = format!("{}/crates/{}", CRATES_IO_API, name);
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch crate info")?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Ok(None);
        }
        let crate_response: CrateResponse = serde_json::from_slice(&bytes)
            .context("Failed to parse response")?;

        Ok(Some(crate_response.crate_info.max_version))
    }
}