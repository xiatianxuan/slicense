use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

const CRATES_IO_API: &str = "https://crates.io/api/v1";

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
    client: Arc<Client>,
    cache: Arc<std::sync::Mutex<HashMap<String, Option<String>>>>,
}

impl CratesIoClient {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("slicense/0.1.0")
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            client: Arc::new(client),
            cache: Arc::new(std::sync::Mutex::new(HashMap::new())),
        })
    }

    pub async fn get_license(&self, name: &str, version: &str) -> Result<Option<String>> {
        let cache_key = format!("{}:{}", name, version);
        if let Some(cached) = self.cache.lock().unwrap().get(&cache_key) {
            return Ok(cached.clone());
        }

        let url = format!("{}/crates/{}/{}", CRATES_IO_API, name, version);
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch crate info")?;

        if !response.status().is_success() {
            self.cache.lock().unwrap().insert(cache_key, None);
            return Ok(None);
        }

        let version_response: VersionResponse = response
            .json()
            .await
            .context("Failed to parse response")?;

        let license = version_response.version.license;
        self.cache.lock().unwrap().insert(cache_key, license.clone());
        Ok(license)
    }

    #[allow(dead_code)]
    pub async fn get_latest_version(&self, name: &str) -> Result<Option<String>> {
        let url = format!("{}/crates/{}", CRATES_IO_API, name);
        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to fetch crate info")?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let crate_response: CrateResponse = response
            .json()
            .await
            .context("Failed to parse response")?;

        Ok(Some(crate_response.crate_info.max_version))
    }
}