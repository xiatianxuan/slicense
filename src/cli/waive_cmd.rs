use crate::config::SlicenseConfig;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(path: PathBuf, package: Option<String>, reason: Option<String>, list: bool) -> Result<()> {
    if list {
        return run_list(path);
    }

    let package = package.with_context(|| {
        if list {
            "Cannot happen"
        } else {
            "Package name is required. Use `slicense waive <package>` or `--list` to show existing waivers."
        }
    })?;

    // 加载当前配置
    let mut config = SlicenseConfig::load(&path)?;

    // 检查是否已经豁免
    if config.ignore_packages.contains(&package) {
        anyhow::bail!(
            "Package '{}' is already waived. (current reason not stored separately)",
            package
        );
    }

    // 添加豁免
    config.ignore_packages.push(package.clone());

    // 如果提供了原因，记录到 custom_rules
    if let Some(ref r) = reason {
        config.custom_rules.push(crate::config::CustomRule {
            name: format!("waive-{}", package),
            license: package.clone(),
            rule_type: "waive".to_string(),
            description: Some(r.clone()),
        });
    }

    // 保存配置
    config.save(&path)?;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct WaiveResult {
            package: String,
            waived: bool,
            reason: Option<String>,
        }
        output::json(&WaiveResult {
            package,
            waived: true,
            reason,
        });
    } else {
        println!(
            "{} {} {}",
            "✓".green().bold(),
            format!("Waived '{}'.", package).bold(),
            "This package will be ignored in future checks."
                .dimmed()
        );
        if let Some(r) = reason {
            println!("  Reason: {}", r.dimmed());
        }
    }

    Ok(())
}

fn run_list(path: PathBuf) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct WaiverEntry {
            package: String,
            reason: Option<String>,
            date: String,
        }
        let entries: Vec<WaiverEntry> = config
            .ignore_packages
            .iter()
            .map(|p| {
                // 查找匹配的 custom_rule 作为 reason
                let reason = config
                    .custom_rules
                    .iter()
                    .find(|r| r.name == format!("waive-{}", p))
                    .and_then(|r| r.description.clone());
                WaiverEntry {
                    package: p.clone(),
                    reason,
                    date: String::new(), // 暂不存储日期
                }
            })
            .collect();
        output::json(&entries);
    } else {
        if config.ignore_packages.is_empty() {
            println!("{}", "No packages are currently waived.".dimmed());
            return Ok(());
        }

        println!("{}", "┌─ Waived Packages ─────────────────────".bold());
        for p in &config.ignore_packages {
            let reason = config
                .custom_rules
                .iter()
                .find(|r| r.name == format!("waive-{}", p))
                .and_then(|r| r.description.as_deref())
                .unwrap_or("(no reason given)");
            println!("│ {}  {}", p.cyan().bold(), reason.dimmed());
        }
        println!("{}", "└────────────────────────────────────────".dimmed());
    }

    Ok(())
}
