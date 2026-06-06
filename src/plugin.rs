use crate::models::ProjectInfo;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 验证插件名称仅包含安全字符（字母、数字、连字符、下划线）
fn validate_plugin_name(name: &str) -> Result<()> {
    if name.is_empty() {
        anyhow::bail!("Plugin name must not be empty");
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        anyhow::bail!(
            "Invalid plugin name '{}': only alphanumeric, hyphen and underscore allowed",
            name
        );
    }
    Ok(())
}

/// 验证路径在允许的根目录内（防止路径遍历）
fn assert_path_within(base: &Path, target: &Path) -> Result<PathBuf> {
    let canonical_base = base
        .canonicalize()
        .context("Failed to canonicalize base directory")?;
    let canonical_target = target
        .canonicalize()
        .context("Failed to canonicalize target path")?;
    if !canonical_target.starts_with(&canonical_base) {
        anyhow::bail!(
            "Path traversal detected: {:?} is outside {:?}",
            target,
            base
        );
    }
    Ok(canonical_target)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub plugin_type: PluginType,
    pub executable: PathBuf,
    pub config: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PluginType {
    Detector,
    Reporter,
    Checker,
    Fixer,
}

pub struct PluginManager {
    plugins: Vec<Plugin>,
    plugins_dir: PathBuf,
}

struct Plugin {
    manifest: PluginManifest,
    path: PathBuf,
}

impl PluginManager {
    pub fn new(plugins_dir: Option<&Path>) -> Result<Self> {
        let plugins_dir = match plugins_dir {
            Some(p) => p.to_path_buf(),
            None => {
                let config_dir = dirs::config_dir()
                    .context("Cannot determine config directory. Use --plugins-dir to specify one.")?;
                config_dir.join("slicense").join("plugins")
            }
        };

        fs::create_dir_all(&plugins_dir)?;

        Ok(Self {
            plugins: Vec::new(),
            plugins_dir,
        })
    }

    pub fn load_plugins(&mut self) -> Result<()> {
        if !self.plugins_dir.exists() {
            return Ok(());
        }

        for entry in fs::read_dir(&self.plugins_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                let manifest_path = path.join("plugin.toml");
                if manifest_path.exists() {
                    match self.load_plugin(&path, &manifest_path) {
                        Ok(plugin) => self.plugins.push(plugin),
                        Err(e) => eprintln!("Failed to load plugin {:?}: {}", path, e),
                    }
                }
            }
        }

        Ok(())
    }

    fn load_plugin(&self, path: &Path, manifest_path: &Path) -> Result<Plugin> {
        let content = fs::read_to_string(manifest_path)?;
        let manifest: PluginManifest = toml::from_str(&content)
            .context("Failed to parse plugin manifest")?;

        Ok(Plugin {
            manifest,
            path: path.to_path_buf(),
        })
    }

    pub fn list_plugins(&self) -> Vec<&PluginManifest> {
        self.plugins.iter().map(|p| &p.manifest).collect()
    }

    pub fn run_detector(&self, project_path: &Path) -> Result<Vec<String>> {
        let mut results = Vec::new();

        for plugin in &self.plugins {
            if matches!(plugin.manifest.plugin_type, PluginType::Detector) {
                let executable = plugin.path.join(&plugin.manifest.executable);
                let canonical_exec = match assert_path_within(&plugin.path, &executable) {
                    Ok(p) => p,
                    Err(_) => continue, // 跳过路径遍历的插件
                };
                if canonical_exec.exists() {
                    let output = Command::new(&canonical_exec)
                        .arg(project_path)
                        .output()?;

                    if output.status.success() {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        results.push(stdout.to_string());
                    }
                }
            }
        }

        Ok(results)
    }

    pub fn run_reporter(&self, project: &ProjectInfo, format: &str) -> Result<String> {
        for plugin in &self.plugins {
            if matches!(plugin.manifest.plugin_type, PluginType::Reporter) {
                if plugin.manifest.config.get("format").map(|s| s.as_str()) == Some(format) {
                    let executable = plugin.path.join(&plugin.manifest.executable);
                    let canonical_exec = assert_path_within(&plugin.path, &executable)
                        .context("Plugin executable path traversal rejected")?;
                    if canonical_exec.exists() {
                        let input = serde_json::to_string(project)?;
                        let output = Command::new(&canonical_exec)
                            .arg(&input)
                            .output()?;

                        if output.status.success() {
                            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
                        }
                    }
                }
            }
        }

        Err(anyhow::anyhow!("No plugin found for format: {}", format))
    }

    #[allow(dead_code)]
    pub fn install_plugin(&self, name: &str, _url: &str) -> Result<()> {
        validate_plugin_name(name)?;
        let plugin_dir = self.plugins_dir.join(name);
        // 验证解析后的路径在 plugins_dir 内
        let _ = assert_path_within(&self.plugins_dir, &plugin_dir)
            .or_else(|_| {
                // 目录尚不存在时 canonicalize 会失败，改为检查组件
                let resolved = self.plugins_dir.join(name);
                if resolved.starts_with(&self.plugins_dir) {
                    Ok(resolved)
                } else {
                    anyhow::bail!("Path traversal detected in plugin name")
                }
            })?;
        fs::create_dir_all(&plugin_dir)?;

        // 这里可以扩展为从 URL 下载插件
        println!("Plugin '{}' installed to {:?}", name, plugin_dir);
        Ok(())
    }

    pub fn uninstall_plugin(&self, name: &str) -> Result<()> {
        validate_plugin_name(name)?;
        let plugin_dir = self.plugins_dir.join(name);
        if plugin_dir.exists() {
            // 验证目录在 plugins_dir 内（防止路径遍历删除任意目录）
            assert_path_within(&self.plugins_dir, &plugin_dir)?;
            fs::remove_dir_all(&plugin_dir)?;
            println!("Plugin '{}' uninstalled", name);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_plugin_manager_creation() {
        let temp_dir = TempDir::new().unwrap();
        let manager = PluginManager::new(Some(temp_dir.path())).unwrap();
        assert!(manager.list_plugins().is_empty());
    }

    #[test]
    fn test_validate_plugin_name_valid() {
        assert!(validate_plugin_name("my-plugin").is_ok());
        assert!(validate_plugin_name("plugin_v2").is_ok());
        assert!(validate_plugin_name("test123").is_ok());
    }

    #[test]
    fn test_validate_plugin_name_rejects_path_traversal() {
        assert!(validate_plugin_name("../evil").is_err());
        assert!(validate_plugin_name("../../etc/passwd").is_err());
        assert!(validate_plugin_name("good/bad").is_err());
        assert!(validate_plugin_name("").is_err());
        assert!(validate_plugin_name("with space").is_err());
    }

    #[test]
    fn test_uninstall_rejects_path_traversal() {
        let temp_dir = TempDir::new().unwrap();
        let manager = PluginManager::new(Some(temp_dir.path())).unwrap();

        // 路径遍历应被拒绝
        let result = manager.uninstall_plugin("../../important");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Invalid plugin name"));
    }

    #[test]
    fn test_install_rejects_path_traversal() {
        let temp_dir = TempDir::new().unwrap();
        let manager = PluginManager::new(Some(temp_dir.path())).unwrap();

        let result = manager.install_plugin("../evil", "http://example.com");
        assert!(result.is_err());
    }
}