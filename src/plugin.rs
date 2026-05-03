use crate::models::ProjectInfo;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
        let plugins_dir = plugins_dir
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| {
                dirs::config_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("slicense")
                    .join("plugins")
            });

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
                if executable.exists() {
                    let output = Command::new(&executable)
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
                    if executable.exists() {
                        let input = serde_json::to_string(project)?;
                        let output = Command::new(&executable)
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
        let plugin_dir = self.plugins_dir.join(name);
        fs::create_dir_all(&plugin_dir)?;

        // 这里可以扩展为从 URL 下载插件
        println!("Plugin '{}' installed to {:?}", name, plugin_dir);
        Ok(())
    }

    pub fn uninstall_plugin(&self, name: &str) -> Result<()> {
        let plugin_dir = self.plugins_dir.join(name);
        if plugin_dir.exists() {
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
}