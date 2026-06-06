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

impl SlicenseConfig {
    /// 企业预设：严格合规，禁止 copyleft
    pub fn enterprise_preset() -> Self {
        Self {
            default_license: Some("MIT".to_string()),
            default_author: None,
            ignore_packages: Vec::new(),
            ignore_licenses: Vec::new(),
            templates_dir: None,
            cache_dir: None,
            report_format: Some("markdown".to_string()),
            report_output_dir: None,
            ci: CiConfig {
                fail_on_warning: true,
                fail_on_error: true,
                allowed_licenses: vec![
                    "MIT".to_string(),
                    "Apache-2.0".to_string(),
                    "BSD-2-Clause".to_string(),
                    "BSD-3-Clause".to_string(),
                    "ISC".to_string(),
                ],
                denied_licenses: vec![
                    "GPL-2.0".to_string(),
                    "GPL-3.0".to_string(),
                    "AGPL-3.0".to_string(),
                ],
            },
            custom_rules: Vec::new(),
            language: Some("en".to_string()),
            web: WebConfig::default(),
        }
    }

    /// 创业预设：宽松策略，有警告不阻止
    pub fn startup_preset() -> Self {
        Self {
            default_license: Some("MIT".to_string()),
            default_author: None,
            ignore_packages: Vec::new(),
            ignore_licenses: Vec::new(),
            templates_dir: None,
            cache_dir: None,
            report_format: Some("markdown".to_string()),
            report_output_dir: None,
            ci: CiConfig {
                fail_on_warning: false,
                fail_on_error: true,
                allowed_licenses: vec![
                    "MIT".to_string(),
                    "Apache-2.0".to_string(),
                    "BSD-2-Clause".to_string(),
                    "BSD-3-Clause".to_string(),
                    "ISC".to_string(),
                    "MPL-2.0".to_string(),
                    "LGPL-2.1".to_string(),
                    "LGPL-3.0".to_string(),
                ],
                denied_licenses: vec!["AGPL-3.0".to_string()],
            },
            custom_rules: Vec::new(),
            language: Some("en".to_string()),
            web: WebConfig::default(),
        }
    }

    /// 宽松预设：允许所有许可证，仅记录
    pub fn permissive_preset() -> Self {
        Self {
            default_license: Some("MIT".to_string()),
            default_author: None,
            ignore_packages: Vec::new(),
            ignore_licenses: Vec::new(),
            templates_dir: None,
            cache_dir: None,
            report_format: Some("markdown".to_string()),
            report_output_dir: None,
            ci: CiConfig {
                fail_on_warning: false,
                fail_on_error: false,
                allowed_licenses: Vec::new(), // 空 = 全部允许
                denied_licenses: Vec::new(),
            },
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
    /// 从全局配置 + 项目配置 + 环境变量加载（层级合并）
    pub fn load(project_path: &Path) -> Result<Self> {
        // 1. 加载全局配置
        let global_config = Self::load_global().unwrap_or_default();

        // 2. 加载项目配置
        let project_config_path = project_path.join(".slicense.toml");
        let project_config = if project_config_path.exists() {
            let content = fs::read_to_string(&project_config_path)
                .context(format!("Failed to read config at {:?}", project_config_path))?;
            let config: SlicenseConfig = toml::from_str(&content)
                .context("Failed to parse .slicense.toml")?;
            Some(config)
        } else {
            None
        };

        // 3. 合并：项目配置覆盖全局配置
        let mut config = global_config;
        if let Some(proj) = project_config {
            config.merge_with(proj);
        }

        // 4. 环境变量覆盖
        config.apply_env_overrides();

        // 5. 验证路径字段安全性
        config.validate_paths()?;

        Ok(config)
    }

    /// 加载全局配置 ~/.config/slicense/config.toml
    pub fn load_global() -> Result<Self> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("slicense");
        let config_path = config_dir.join("config.toml");

        if config_path.exists() {
            let content = fs::read_to_string(&config_path)
                .context(format!("Failed to read global config at {:?}", config_path))?;
            let config: SlicenseConfig = toml::from_str(&content)
                .context("Failed to parse global config")?;
            Ok(config)
        } else {
            Ok(Self::default())
        }
    }

    /// 保存全局配置
    pub fn save_global(&self) -> Result<()> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("slicense");
        fs::create_dir_all(&config_dir)?;
        let config_path = config_dir.join("config.toml");
        let content = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;
        fs::write(&config_path, content)?;
        Ok(())
    }

    /// 合并项目配置（项目配置覆盖全局配置）
    fn merge_with(&mut self, other: SlicenseConfig) {
        if other.default_license.is_some() {
            self.default_license = other.default_license;
        }
        if other.default_author.is_some() {
            self.default_author = other.default_author;
        }
        if !other.ignore_packages.is_empty() {
            self.ignore_packages = other.ignore_packages;
        }
        if !other.ignore_licenses.is_empty() {
            self.ignore_licenses = other.ignore_licenses;
        }
        if other.templates_dir.is_some() {
            self.templates_dir = other.templates_dir;
        }
        if other.cache_dir.is_some() {
            self.cache_dir = other.cache_dir;
        }
        if other.report_format.is_some() {
            self.report_format = other.report_format;
        }
        if other.report_output_dir.is_some() {
            self.report_output_dir = other.report_output_dir;
        }
        if other.language.is_some() {
            self.language = other.language;
        }
        // CI 配置：逐字段合并
        if !other.ci.allowed_licenses.is_empty() {
            self.ci.allowed_licenses = other.ci.allowed_licenses;
        }
        if !other.ci.denied_licenses.is_empty() {
            self.ci.denied_licenses = other.ci.denied_licenses;
        }
        // fail_on_warning 和 fail_on_error 是 bool，用 serde(default) 无法区分
        // 只有当项目配置文件存在时才覆盖（这里通过非默认值判断）
        // 注意：这无法区分"显式设置为默认值"和"未设置"
        if other.ci.fail_on_warning != CiConfig::default().fail_on_warning {
            self.ci.fail_on_warning = other.ci.fail_on_warning;
        }
        if other.ci.fail_on_error != CiConfig::default().fail_on_error {
            self.ci.fail_on_error = other.ci.fail_on_error;
        }
        if !other.custom_rules.is_empty() {
            self.custom_rules = other.custom_rules;
        }
        // Web 配置
        if other.web.port != 8080 {
            self.web.port = other.web.port;
        }
        if other.web.open_browser != WebConfig::default().open_browser {
            self.web.open_browser = other.web.open_browser;
        }
    }

    /// 应用环境变量覆盖
    fn apply_env_overrides(&mut self) {
        if let Ok(license) = std::env::var("SLICENSE_DEFAULT_LICENSE") {
            self.default_license = Some(license);
        }
        if let Ok(author) = std::env::var("SLICENSE_DEFAULT_AUTHOR") {
            self.default_author = Some(author);
        }
        if let Ok(lang) = std::env::var("SLICENSE_LANGUAGE") {
            self.language = Some(lang);
        }
        if let Ok(format) = std::env::var("SLICENSE_REPORT_FORMAT") {
            self.report_format = Some(format);
        }
        if let Ok(port) = std::env::var("SLICENSE_WEB_PORT") {
            if let Ok(port) = port.parse() {
                self.web.port = port;
            }
        }
    }

    /// 验证配置中的路径字段不包含路径遍历组件
    fn validate_paths(&self) -> Result<()> {
        let check_path = |p: &Path| -> Result<()> {
            for component in p.components() {
                if let std::path::Component::ParentDir = component {
                    anyhow::bail!(
                        "Path {:?} contains '..' which is not allowed in config paths",
                        p
                    );
                }
            }
            Ok(())
        };
        if let Some(ref p) = self.templates_dir {
            check_path(p)?;
        }
        if let Some(ref p) = self.cache_dir {
            check_path(p)?;
        }
        if let Some(ref p) = self.report_output_dir {
            check_path(p)?;
        }
        Ok(())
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