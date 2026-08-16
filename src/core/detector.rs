use crate::cache::LicenseCache;
use crate::models::{LicenseType, ProjectInfo};
use crate::package_manager;
use crate::utils::CratesIoClient;
use anyhow::Result;
use std::path::Path;

pub struct LicenseDetector {
    client: CratesIoClient,
    cache: LicenseCache,
}

impl LicenseDetector {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: CratesIoClient::new()?,
            cache: LicenseCache::new(None)?,
        })
    }

    pub fn with_cache(cache_dir: Option<&Path>) -> Result<Self> {
        Ok(Self {
            client: CratesIoClient::new()?,
            cache: LicenseCache::new(cache_dir)?,
        })
    }

    /// 检测项目的许可证信息，使用 PackageManager trait 自动识别项目类型
    pub async fn detect(&mut self, path: &Path) -> Result<ProjectInfo> {
        let project_type = package_manager::detect_project_type(path);

        if project_type == package_manager::ProjectType::Unknown {
            anyhow::bail!(
                "Unable to detect project type at {:?}. Supported: Cargo, npm, Go, pip.",
                path
            );
        }

        let mut project = package_manager::parse_project(path)?;

        // 对于 Cargo 项目，从 crates.io 补充许可证信息
        if project_type == package_manager::ProjectType::Cargo {
            self.enrich_cargo_licenses(&mut project).await?;
        }

        // 对于其他生态，如果有可用的在线查询，也可以补充

        Ok(project)
    }

    /// 从 crates.io 查询 Cargo 依赖的许可证信息（并发 + 缓存）
    async fn enrich_cargo_licenses(&mut self, project: &mut ProjectInfo) -> Result<()> {
        // 先收集需要查询的依赖 (name, version)
        let pending: Vec<(String, String)> = project
            .dependencies
            .iter()
            .filter(|d| d.license.is_none())
            .map(|d| (d.name.clone(), d.version.clone()))
            .collect();

        let mut needs_network = Vec::new();

        for (name, version) in &pending {
            // 检查磁盘缓存
            if let Some(cached) = self.cache.get(name, version) {
                if let Some(license_str) = cached {
                    if let Some(d) = project.dependencies.iter_mut().find(|d| d.name == *name && d.version == *version) {
                        d.license = Some(LicenseType::from_str(&license_str));
                    }
                }
                continue;
            }
            needs_network.push((name.clone(), version.clone()));
        }

        // 并发查询 crates.io（但不借用 self）
        if !needs_network.is_empty() {
            let mut results = Vec::new();
            for (name, version) in &needs_network {
                results.push(self.client.get_license(name, version));
            }
            let network_results: Vec<Result<Option<String>>> = futures::future::join_all(results).await;

            for ((name, version), result) in needs_network.into_iter().zip(network_results.into_iter()) {
                let license_str = result.ok().flatten();
                let license = license_str.as_ref().map(|s| LicenseType::from_str(s));

                // 更新依赖
                if let Some(dep) = project.dependencies.iter_mut().find(|d| d.name == name && d.version == version) {
                    dep.license = license;
                }

                // 写入磁盘缓存
                self.cache.set(&name, &version, license_str);
            }

            // 保存缓存
            self.cache.save().ok();
        }

        Ok(())
    }
}