use crate::config::SlicenseConfig;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;

use super::ConfigAction;

pub async fn run(action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Init { path, preset } => {
            let config = if let Some(p) = preset {
                match p.as_str() {
                    "enterprise" => SlicenseConfig::enterprise_preset(),
                    "startup" => SlicenseConfig::startup_preset(),
                    "permissive" => SlicenseConfig::permissive_preset(),
                    _ => anyhow::bail!(
                        "Unknown preset '{}'. Use: enterprise, startup, permissive",
                        p
                    ),
                }
            } else {
                SlicenseConfig::default()
            };
            config.save(&path)?;
            println!("{}", format!("✓ {}", i18n::t("config.created")).green().bold());
            println!("  File: {}", path.join(".slicense.toml").display());
        }
        ConfigAction::Show { path } => {
            let config = SlicenseConfig::load(&path)?;
            println!("{}:", i18n::t("config.current").bold());
            println!("{}", toml::to_string_pretty(&config)?);
        }
        ConfigAction::Set { key, value, path } => {
            let mut config = SlicenseConfig::load(&path)?;

            match key.as_str() {
                "default_license" => config.default_license = Some(value.clone()),
                "default_author" => config.default_author = Some(value.clone()),
                "language" => config.language = Some(value.clone()),
                "report_format" => config.report_format = Some(value.clone()),
                "web.port" => config.web.port = value.parse()?,
                "ci.fail_on_warning" => config.ci.fail_on_warning = value.parse()?,
                "ci.fail_on_error" => config.ci.fail_on_error = value.parse()?,
                _ => {
                    anyhow::bail!("{}: {}", i18n::t("config.unknown_key"), key);
                }
            }

            config.save(&path)?;
            println!("{}", format!("✓ {}", i18n::t("config.updated")).green().bold());
            println!("  {} = {}", key, value);
        }
    }

    Ok(())
}
