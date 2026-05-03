use crate::config::SlicenseConfig;
use crate::core::LicenseDetector;
use crate::fix::AutoFixer;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, license: Option<String>, author: Option<String>) -> Result<()> {
    let mut config = SlicenseConfig::load(&path)?;

    if let Some(lic) = license {
        config.default_license = Some(lic);
    }
    if let Some(auth) = author {
        config.default_author = Some(auth);
    }

    println!("{}: {}", i18n::t("fix.scanning").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let fixer = AutoFixer::new(config);
    let result = fixer.fix(&path, &project)?;

    if result.actions.is_empty() {
        println!("{}", format!("✓ {}", i18n::t("fix.no_fixes")).green().bold());
    } else {
        println!("\n{}:", i18n::t("fix.results").bold());
        for action in &result.actions {
            println!("  ✓ {}", action.description.green());
            if let Some(file) = &action.file {
                println!("    {}: {}", i18n::t("common.output"), file);
            }
        }
    }

    Ok(())
}
