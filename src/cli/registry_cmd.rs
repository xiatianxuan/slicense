use crate::config::SlicenseConfig;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

use super::RegistryAction;

pub fn run(path: PathBuf, action: RegistryAction) -> Result<()> {
    match action {
        RegistryAction::List => run_list(path),
        RegistryAction::Add { name, url, ecosystem } => run_add(path, name, url, ecosystem),
        RegistryAction::Remove { name } => run_remove(path, name),
    }
}

fn run_list(path: PathBuf) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;

    // 内置 registry
    let builtin = vec![
        ("crates.io", "https://crates.io/api/v1", "cargo"),
        ("npmjs.org", "https://registry.npmjs.org", "npm"),
        ("PyPI", "https://pypi.org/pypi", "pip"),
        ("Go Proxy", "https://proxy.golang.org", "go"),
        ("Maven Central", "https://search.maven.org", "maven"),
    ];

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct RegistryEntry {
            name: String,
            url: String,
            ecosystem: String,
            builtin: bool,
        }
        let mut entries: Vec<RegistryEntry> = builtin
            .iter()
            .map(|(n, u, e)| RegistryEntry {
                name: n.to_string(),
                url: u.to_string(),
                ecosystem: e.to_string(),
                builtin: true,
            })
            .collect();
        // 自定义 registry 暂存于 config 的 custom_rules 中（简化为用一个字段）
        for rule in &config.custom_rules {
            if rule.rule_type == "registry" {
                entries.push(RegistryEntry {
                    name: rule.name.clone(),
                    url: rule.license.clone(),
                    ecosystem: rule.description.clone().unwrap_or_default(),
                    builtin: false,
                });
            }
        }
        output::json(&entries);
    } else {
        println!("{}", "┌─ Built-in Registries ────────────────".bold());
        for (name, url, eco) in &builtin {
            println!("│ {}  {:<15}  {}  ({})", "●".green(), name, url.dimmed(), eco);
        }

        let custom: Vec<_> = config
            .custom_rules
            .iter()
            .filter(|r| r.rule_type == "registry")
            .collect();

        if !custom.is_empty() {
            println!("│");
            println!("{}", "┌─ Custom Registries ─────────────────".bold());
            for rule in &custom {
                println!(
                    "│ {}  {:<15}  {}  ({})",
                    "◈".yellow(),
                    rule.name,
                    rule.license.dimmed(),
                    rule.description.as_deref().unwrap_or("")
                );
            }
        }
        println!("{}", "└────────────────────────────────────────".dimmed());
    }

    Ok(())
}

fn run_add(path: PathBuf, name: String, url: String, ecosystem: Option<String>) -> Result<()> {
    let mut config = SlicenseConfig::load(&path)?;

    // 检查是否已存在
    if config.custom_rules.iter().any(|r| r.name == name && r.rule_type == "registry") {
        anyhow::bail!("Registry '{}' already exists", name);
    }

    config.custom_rules.push(crate::config::CustomRule {
        name: format!("registry-{}", name),
        license: url,
        rule_type: "registry".to_string(),
        description: ecosystem,
    });

    config.save(&path)?;

    println!(
        "{} {}",
        "✓".green().bold(),
        format!("Added custom registry '{}'", name).bold()
    );

    Ok(())
}

fn run_remove(path: PathBuf, name: String) -> Result<()> {
    let mut config = SlicenseConfig::load(&path)?;

    let before = config.custom_rules.len();
    config.custom_rules.retain(|r| {
        !(r.name == format!("registry-{}", name) && r.rule_type == "registry")
    });

    if config.custom_rules.len() == before {
        anyhow::bail!("Registry '{}' not found", name);
    }

    config.save(&path)?;

    println!(
        "{} {}",
        "✓".green().bold(),
        format!("Removed custom registry '{}'", name).bold()
    );

    Ok(())
}
