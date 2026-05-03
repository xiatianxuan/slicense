use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlicenseConfig {
    /// 项目默认许可证
    pub default_license: Option<String>,
    /// 默认作者
    pub default_author: Option<String>,
    /// 忽略的依赖包
    pub ignore_packages: Vec<String>,
    /// 忽略的许可证类型
    pub ignore_licenses: Vec<String>,
    /// 自定义许可证模板目录
    pub templates_dir: Option<PathBuf>,
    /// 缓存目录
    pub cache_dir: Option<PathBuf>,
    /// 报告默认格式
    pub report_format: Option<String>,
    /// 报告默认输出目录
    pub report_output_dir: Option<PathBuf>,
    /// CI 模式配置
    pub ci: CiConfig,
    /// 自定义许可证规则
    pub custom_rules: Vec<CustomRule>,
    /// 国际化语言
    pub language: Option<String>,
    /// Web UI 配置
    pub web: WebConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CiConfig {
    /// 是否在警告时失败
    pub fail_on_warning: bool,
    /// 是否在错误时失败
    pub fail_on_error: bool,
    /// 允许的许可证列表
    pub allowed_licenses: Vec<String>,
    /// 禁止的许可证列表
    pub denied_licenses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRule {
    /// 规则名称
    pub name: String,
    /// 匹配的许可证
    pub license: String,
    /// 规则类型 (allow/deny/warn)
    pub rule_type: String,
    /// 规则描述
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebConfig {
    /// Web UI 端口
    pub port: u16,
    /// 是否自动打开浏览器
    pub open_browser: bool,
}

impl Default for SlicenseConfig {
    fn default() -> Self {
        Self {
            default_license: None,
            default_author: None,
            ignore_packages: Vec::new(),
            ignore_licenses: Vec::new(),
            templates_dir: None,
            cache_dir: None,
            report_format: Some("markdown".to_string()),
            report_output_dir: None,
            ci: CiConfig::default(),
            custom_rules: Vec::new(),
            language: Some("en".to_string()),
            web: WebConfig::default(),
        }
    }
}

impl Default for CiConfig {
    fn default() -> Self {
        Self {
            fail_on_warning: false,
            fail_on_error: true,
            allowed_licenses: Vec::new(),
            denied_licenses: Vec::new(),
        }
    }
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            port: 8080,
            open_browser: true,
        }
    }
}

impl SlicenseConfig {
    /// 从项目目录加载配置
    pub fn load(project_path: &Path) -> Result<Self> {
        let config_path = project_path.join(".slicense.toml");
        if config_path.exists() {
            let content = fs::read_to_string(&config_path)
                .context(format!("Failed to read config at {:?}", config_path))?;
            let config: SlicenseConfig = toml::from_str(&content)
                .context("Failed to parse .slicense.toml")?;
            Ok(config)
        } else {
            Ok(Self::default())
        }
    }

    /// 保存配置到文件
    pub fn save(&self, project_path: &Path) -> Result<()> {
        let config_path = project_path.join(".slicense.toml");
        let content = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;
        fs::write(&config_path, content)
            .context(format!("Failed to write config to {:?}", config_path))?;
        Ok(())
    }

    /// 生成默认配置文件
    pub fn generate_default(project_path: &Path) -> Result<()> {
        let config = Self::default();
        config.save(project_path)?;
        Ok(())
    }

    /// 检查包是否被忽略
    pub fn is_package_ignored(&self, package: &str) -> bool {
        self.ignore_packages.iter().any(|p| p == package)
    }

    /// 检查许可证是否被忽略
    pub fn is_license_ignored(&self, license: &str) -> bool {
        self.ignore_licenses.iter().any(|l| l == license)
    }

    /// 检查许可证是否在允许列表中
    pub fn is_license_allowed(&self, license: &str) -> bool {
        if self.ci.allowed_licenses.is_empty() {
            return true;
        }
        self.ci.allowed_licenses.iter().any(|l| l == license)
    }

    /// 检查许可证是否在禁止列表中
    pub fn is_license_denied(&self, license: &str) -> bool {
        self.ci.denied_licenses.iter().any(|l| l == license)
    }

    /// 获取自定义规则
    pub fn get_custom_rule(&self, license: &str) -> Option<&CustomRule> {
        self.custom_rules.iter().find(|r| r.license == license)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = SlicenseConfig::default();
        assert!(config.default_license.is_none());
        assert!(config.ignore_packages.is_empty());
        assert_eq!(config.ci.fail_on_error, true);
    }

    #[test]
    fn test_save_and_load_config() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();

        let mut config = SlicenseConfig::default();
        config.default_license = Some("MIT".to_string());
        config.ignore_packages = vec!["test-pkg".to_string()];

        config.save(path).unwrap();
        let loaded = SlicenseConfig::load(path).unwrap();

        assert_eq!(loaded.default_license, Some("MIT".to_string()));
        assert_eq!(loaded.ignore_packages, vec!["test-pkg".to_string()]);
    }

    #[test]
    fn test_is_package_ignored() {
        let mut config = SlicenseConfig::default();
        config.ignore_packages = vec!["pkg1".to_string(), "pkg2".to_string()];

        assert!(config.is_package_ignored("pkg1"));
        assert!(config.is_package_ignored("pkg2"));
        assert!(!config.is_package_ignored("pkg3"));
    }

    #[test]
    fn test_is_license_allowed() {
        let mut config = SlicenseConfig::default();
        config.ci.allowed_licenses = vec!["MIT".to_string(), "Apache-2.0".to_string()];

        assert!(config.is_license_allowed("MIT"));
        assert!(config.is_license_allowed("Apache-2.0"));
        assert!(!config.is_license_allowed("GPL-3.0"));
    }
}