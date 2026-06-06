//! 多包管理器 Registry 在线许可证查询
//!
//! 支持 npm / PyPI / Go Proxy / Maven Central
//! 支持并行查询（tokio::join_all + Semaphore 限流）

use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, Semaphore};

/// 统一的 Registry 客户端（线程安全，支持并行查询）
pub struct RegistryClient {
    http: Client,
    /// 内存缓存（使用 Arc<Mutex> 以支持并行访问）
    cache: Arc<Mutex<HashMap<String, Option<String>>>>,
    /// 并发限制信号量
    semaphore: Arc<Semaphore>,
}

impl RegistryClient {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("slicense/0.1.0")
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            http,
            cache: Arc::new(Mutex::new(HashMap::new())),
            semaphore: Arc::new(Semaphore::new(10)), // 最多 10 个并发请求
        })
    }

    fn cache_key(ecosystem: &str, name: &str, version: &str) -> String {
        format!("{}:{}:{}", ecosystem, name, version)
    }

    // ========================================================================
    // 单个查询方法
    // ========================================================================

    /// 获取 npm 包的许可证
    pub async fn get_npm_license(&self, name: &str, version: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            // 离线模式：仅查缓存
            let key = Self::cache_key("npm", name, version);
            let cache = self.cache.lock().await;
            return Ok(cache.get(&key).cloned().flatten());
        }

        let key = Self::cache_key("npm", name, version);

        // 检查缓存
        {
            let cache = self.cache.lock().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        let _permit = self.semaphore.acquire().await?;

        let url = format!("https://registry.npmjs.org/{}/{}", name, version);
        let resp = self.http.get(&url).send().await?;

        let license = if resp.status().is_success() {
            let data: NpmVersionResponse = resp.json().await?;
            data.license.map(|l| l.to_string())
        } else {
            // 回退：尝试不带版本查询 latest
            let url_all = format!("https://registry.npmjs.org/{}", name);
            if let Ok(resp2) = self.http.get(&url_all).send().await {
                if resp2.status().is_success() {
                    if let Ok(data) = resp2.json::<NpmRegistryResponse>().await {
                        data.license.map(|l| l.to_string())
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };

        self.cache.lock().await.insert(key, license.clone());
        Ok(license)
    }

    /// 获取 PyPI 包的许可证
    pub async fn get_pypi_license(&self, name: &str, version: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            let key = Self::cache_key("pypi", name, version);
            let cache = self.cache.lock().await;
            return Ok(cache.get(&key).cloned().flatten());
        }

        let key = Self::cache_key("pypi", name, version);

        {
            let cache = self.cache.lock().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        let _permit = self.semaphore.acquire().await?;

        let url = format!("https://pypi.org/pypi/{}/{}/json", name, version);
        let resp = self.http.get(&url).send().await?;

        let license = if resp.status().is_success() {
            let data: PyPiResponse = resp.json().await?;
            data.info.license_expression
                .or(data.info.license)
                .filter(|l| !l.is_empty() && l != "UNKNOWN")
        } else {
            // 回退到不带版本的 URL
            let url_all = format!("https://pypi.org/pypi/{}/json", name);
            if let Ok(resp2) = self.http.get(&url_all).send().await {
                if resp2.status().is_success() {
                    if let Ok(data) = resp2.json::<PyPiResponse>().await {
                        data.info.license_expression
                            .or(data.info.license)
                            .filter(|l| !l.is_empty() && l != "UNKNOWN")
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };

        self.cache.lock().await.insert(key, license.clone());
        Ok(license)
    }

    /// 获取 Go 模块的许可证（通过 proxy.golang.org 的 LICENSE 文件）
    pub async fn get_go_license(&self, module: &str, version: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            let key = Self::cache_key("go", module, version);
            let cache = self.cache.lock().await;
            return Ok(cache.get(&key).cloned().flatten());
        }

        let key = Self::cache_key("go", module, version);

        {
            let cache = self.cache.lock().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        let _permit = self.semaphore.acquire().await?;

        let encoded_module = module.replace('/', "%2F");
        let license_url = format!(
            "https://proxy.golang.org/{}/{}/LICENSE",
            encoded_module, version
        );

        let license = if let Ok(resp) = self.http.get(&license_url).send().await {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    Self::infer_license_from_text(&text)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        self.cache.lock().await.insert(key, license.clone());
        Ok(license)
    }

    /// 获取 Maven Central 包的许可证
    pub async fn get_maven_license(
        &self,
        group_id: &str,
        artifact_id: &str,
        version: &str,
    ) -> Result<Option<String>> {
        if crate::output::is_offline() {
            let key = Self::cache_key("maven", &format!("{}:{}", group_id, artifact_id), version);
            let cache = self.cache.lock().await;
            return Ok(cache.get(&key).cloned().flatten());
        }

        let key = Self::cache_key("maven", &format!("{}:{}", group_id, artifact_id), version);

        {
            let cache = self.cache.lock().await;
            if let Some(cached) = cache.get(&key) {
                return Ok(cached.clone());
            }
        }

        let _permit = self.semaphore.acquire().await?;

        let url = format!(
            "https://search.maven.org/solrsearch/select?q=g:{}+AND+a:{}+AND+v:{}&rows=1&wt=json",
            group_id, artifact_id, version
        );

        let license = if let Ok(resp) = self.http.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<MavenSearchResponse>().await {
                    data.response.docs.first().and_then(|d| d.license.first().cloned())
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        self.cache.lock().await.insert(key, license.clone());
        Ok(license)
    }

    // ========================================================================
    // Latest version 查询
    // ========================================================================

    /// 获取 npm 包的最新版本
    pub async fn get_npm_latest_version(&self, name: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            return Ok(None);
        }
        let _permit = self.semaphore.acquire().await?;
        let url = format!("https://registry.npmjs.org/{}", name);
        let resp = self.http.get(&url).send().await?;
        if resp.status().is_success() {
            #[derive(Debug, Deserialize)]
            struct NpmDistTags {
                #[serde(rename = "dist-tags")]
                dist_tags: std::collections::HashMap<String, String>,
            }
            if let Ok(data) = resp.json::<NpmDistTags>().await {
                return Ok(data.dist_tags.get("latest").cloned());
            }
        }
        Ok(None)
    }

    /// 获取 PyPI 包的最新版本
    pub async fn get_pypi_latest_version(&self, name: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            return Ok(None);
        }
        let _permit = self.semaphore.acquire().await?;
        let url = format!("https://pypi.org/pypi/{}/json", name);
        let resp = self.http.get(&url).send().await?;
        if resp.status().is_success() {
            #[derive(Debug, Deserialize)]
            struct PyPiLatest {
                info: PyPiLatestInfo,
            }
            #[derive(Debug, Deserialize)]
            struct PyPiLatestInfo {
                version: String,
            }
            if let Ok(data) = resp.json::<PyPiLatest>().await {
                return Ok(Some(data.info.version));
            }
        }
        Ok(None)
    }

    /// 获取 Go 模块的最新版本
    pub async fn get_go_latest_version(&self, module: &str) -> Result<Option<String>> {
        if crate::output::is_offline() {
            return Ok(None);
        }
        let _permit = self.semaphore.acquire().await?;
        let encoded = module.replace('/', "%2F");
        let url = format!("https://proxy.golang.org/{}/@latest", encoded);
        let resp = self.http.get(&url).send().await?;
        if resp.status().is_success() {
            #[derive(Debug, Deserialize)]
            struct GoLatest {
                #[serde(rename = "Version")]
                version: String,
            }
            if let Ok(data) = resp.json::<GoLatest>().await {
                return Ok(Some(data.version));
            }
        }
        Ok(None)
    }

    // ========================================================================
    // 批量并行查询
    // ========================================================================

    /// 批量并行查询 npm 许可证
    pub async fn batch_npm_licenses(
        &self,
        packages: &[(String, String)],
    ) -> Vec<(String, String, Option<String>)> {
        let mut handles = Vec::new();

        for (name, version) in packages {
            let name = name.clone();
            let version = version.clone();
            let client = self.clone_handle();

            let handle = tokio::spawn(async move {
                let license = client.get_npm_license(&name, &version).await.ok().flatten();
                (name, version, license)
            });
            handles.push(handle);
        }

        let mut results = Vec::new();
        for handle in handles {
            if let Ok(result) = handle.await {
                results.push(result);
            }
        }
        results
    }

    /// 批量并行查询 PyPI 许可证
    pub async fn batch_pypi_licenses(
        &self,
        packages: &[(String, String)],
    ) -> Vec<(String, String, Option<String>)> {
        let mut handles = Vec::new();

        for (name, version) in packages {
            let name = name.clone();
            let version = version.clone();
            let client = self.clone_handle();

            let handle = tokio::spawn(async move {
                let license = client.get_pypi_license(&name, &version).await.ok().flatten();
                (name, version, license)
            });
            handles.push(handle);
        }

        let mut results = Vec::new();
        for handle in handles {
            if let Ok(result) = handle.await {
                results.push(result);
            }
        }
        results
    }

    /// 创建一个共享相同缓存和信号量的句柄（用于并行任务）
    fn clone_handle(&self) -> Self {
        Self {
            http: self.http.clone(),
            cache: Arc::clone(&self.cache),
            semaphore: Arc::clone(&self.semaphore),
        }
    }

    // ========================================================================
    // ProjectInfo 许可证补充
    // ========================================================================

    /// 为 ProjectInfo 中缺失许可证的依赖补充在线查询结果
    ///
    /// 根据 project_type 自动选择对应的 registry API：
    /// - "npm" → npmjs.org
    /// - "pip" → pypi.org
    /// - "go" → proxy.golang.org
    /// - "maven" → search.maven.org
    pub async fn enrich_licenses(
        &self,
        project: &mut crate::models::ProjectInfo,
        project_type: &str,
    ) -> usize {
        use crate::models::LicenseType;
        use crate::spdx::SpdxExpression;

        let mut enriched = 0usize;

        for dep in &mut project.dependencies {
            if dep.license.is_some() {
                continue;
            }

            let license_str = match project_type {
                "npm" => self.get_npm_license(&dep.name, &dep.version).await.ok().flatten(),
                "pip" => self.get_pypi_license(&dep.name, &dep.version).await.ok().flatten(),
                "go" => self.get_go_license(&dep.name, &dep.version).await.ok().flatten(),
                "maven" => {
                    let parts: Vec<&str> = dep.name.splitn(2, ':').collect();
                    if parts.len() == 2 {
                        self.get_maven_license(parts[0], parts[1], &dep.version).await.ok().flatten()
                    } else {
                        None
                    }
                }
                _ => None,
            };

            if let Some(ref lic_str) = license_str {
                match SpdxExpression::parse(lic_str) {
                    Ok(expr) => {
                        dep.license = Some(expr.primary_license());
                        dep.spdx_expression = Some(expr);
                    }
                    Err(_) => {
                        dep.license = Some(LicenseType::from_str(lic_str));
                    }
                }
                enriched += 1;
            }
        }

        enriched
    }

    /// 并行版本：使用 tokio 并发查询许可证，带信号量限流
    ///
    /// max_concurrency: 最大并发请求数（建议 10-20）
    pub async fn enrich_licenses_parallel(
        project: &mut crate::models::ProjectInfo,
        project_type: &str,
        max_concurrency: usize,
    ) -> usize {
        use crate::models::LicenseType;
        use crate::spdx::SpdxExpression;

        // 收集需要查询的依赖索引
        let indices: Vec<usize> = project
            .dependencies
            .iter()
            .enumerate()
            .filter(|(_, d)| d.license.is_none())
            .map(|(i, _)| i)
            .collect();

        if indices.is_empty() {
            return 0;
        }

        let client = match Self::new() {
            Ok(c) => c,
            Err(_) => return 0,
        };

        // 覆盖默认信号量并发数
        let client = Self {
            http: client.http,
            cache: client.cache,
            semaphore: Arc::new(Semaphore::new(max_concurrency)),
        };

        let mut handles = Vec::with_capacity(indices.len());

        for &idx in &indices {
            let dep = &project.dependencies[idx];
            let name = dep.name.clone();
            let version = dep.version.clone();
            let eco = project_type.to_string();
            let handle_client = client.clone_handle();

            let handle = tokio::spawn(async move {
                let license = match eco.as_str() {
                    "npm" => handle_client.get_npm_license(&name, &version).await.ok().flatten(),
                    "pip" => handle_client.get_pypi_license(&name, &version).await.ok().flatten(),
                    "go" => handle_client.get_go_license(&name, &version).await.ok().flatten(),
                    "maven" => {
                        let parts: Vec<&str> = name.splitn(2, ':').collect();
                        if parts.len() == 2 {
                            handle_client.get_maven_license(parts[0], parts[1], &version).await.ok().flatten()
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                (idx, license)
            });

            handles.push(handle);
        }

        let mut enriched = 0usize;
        for handle in handles {
            match handle.await {
                Ok((idx, Some(lic_str))) => {
                    let dep = &mut project.dependencies[idx];
                    match SpdxExpression::parse(&lic_str) {
                        Ok(expr) => {
                            dep.license = Some(expr.primary_license());
                            dep.spdx_expression = Some(expr);
                        }
                        Err(_) => {
                            dep.license = Some(LicenseType::from_str(&lic_str));
                        }
                    }
                    enriched += 1;
                }
                _ => {}
            }
        }

        enriched
    }

    // ========================================================================
    // LICENSE 文件内容推断
    // ========================================================================

    fn infer_license_from_text(text: &str) -> Option<String> {
        let lower = text.to_lowercase();
        if lower.contains("mit license") || lower.contains("permission is hereby granted, free of charge") {
            Some("MIT".to_string())
        } else if lower.contains("apache license") && lower.contains("version 2.0") {
            Some("Apache-2.0".to_string())
        } else if lower.contains("gnu affero general public license") {
            Some("AGPL-3.0".to_string())
        } else if lower.contains("gnu lesser general public license") && (lower.contains("version 3") || lower.contains("v3")) {
            Some("LGPL-3.0".to_string())
        } else if lower.contains("gnu lesser general public license") {
            Some("LGPL-2.1".to_string())
        } else if lower.contains("gnu general public license") && lower.contains("version 3") {
            Some("GPL-3.0".to_string())
        } else if lower.contains("gnu general public license") && lower.contains("version 2") {
            Some("GPL-2.0".to_string())
        } else if lower.contains("bsd 3-clause") || lower.contains("neither the name of the copyright holder") || lower.contains("endorse or promote products derived from this software") {
            Some("BSD-3-Clause".to_string())
        } else if lower.contains("bsd 2-clause") || lower.contains("redistribution and use in source and binary forms") {
            Some("BSD-2-Clause".to_string())
        } else if lower.contains("isc license") {
            Some("ISC".to_string())
        } else if lower.contains("mozilla public license") && lower.contains("2.0") {
            Some("MPL-2.0".to_string())
        } else if lower.contains("the unlicense") || lower.contains("unencumbered software released into the public domain") {
            Some("Unlicense".to_string())
        } else {
            None
        }
    }
}

// ============================================================================
// npm Registry 响应结构
// ============================================================================

#[derive(Debug, Deserialize)]
struct NpmVersionResponse {
    license: Option<LicenseField>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum LicenseField {
    String(String),
    Object { #[serde(rename = "type")] license_type: String },
}

impl LicenseField {
    fn to_string(&self) -> String {
        match self {
            LicenseField::String(s) => s.clone(),
            LicenseField::Object { license_type } => license_type.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct NpmRegistryResponse {
    license: Option<LicenseField>,
}

// ============================================================================
// PyPI Registry 响应结构
// ============================================================================

#[derive(Debug, Deserialize)]
struct PyPiResponse {
    info: PyPiInfo,
}

#[derive(Debug, Deserialize)]
struct PyPiInfo {
    license: Option<String>,
    #[serde(rename = "license_expression")]
    license_expression: Option<String>,
}

// ============================================================================
// Maven Central 搜索响应结构
// ============================================================================

#[derive(Debug, Deserialize)]
struct MavenSearchResponse {
    response: MavenResponse,
}

#[derive(Debug, Deserialize)]
struct MavenResponse {
    docs: Vec<MavenDoc>,
}

#[derive(Debug, Deserialize)]
struct MavenDoc {
    #[serde(default)]
    license: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_infer_license_mit() {
        let text = "MIT License\n\nPermission is hereby granted, free of charge...";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("MIT".to_string()));
    }

    #[test]
    fn test_infer_license_apache() {
        let text = "Apache License\nVersion 2.0, January 2004";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("Apache-2.0".to_string()));
    }

    #[test]
    fn test_infer_license_gpl3() {
        let text = "GNU GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("GPL-3.0".to_string()));
    }

    #[test]
    fn test_infer_license_bsd3() {
        let text = "BSD 3-Clause License\n\nNeither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software.";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("BSD-3-Clause".to_string()));
    }

    #[test]
    fn test_infer_license_bsd2_from_redistribution() {
        let text = "Redistribution and use in source and binary forms, with or without modification, are permitted...";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("BSD-2-Clause".to_string()));
    }

    #[test]
    fn test_infer_license_isc() {
        let text = "ISC License\n\nCopyright (c) ...";
        assert_eq!(RegistryClient::infer_license_from_text(text), Some("ISC".to_string()));
    }

    #[test]
    fn test_infer_license_unknown() {
        let text = "Some random text with no license info";
        assert_eq!(RegistryClient::infer_license_from_text(text), None);
    }

    #[test]
    fn test_cache_key() {
        assert_eq!(
            RegistryClient::cache_key("npm", "express", "4.18.2"),
            "npm:express:4.18.2"
        );
    }

    #[test]
    fn test_npm_license_field_string() {
        let field = LicenseField::String("MIT".to_string());
        assert_eq!(field.to_string(), "MIT");
    }

    #[test]
    fn test_npm_license_field_object() {
        let field = LicenseField::Object { license_type: "Apache-2.0".to_string() };
        assert_eq!(field.to_string(), "Apache-2.0");
    }
}
