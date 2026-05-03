use crate::config::SlicenseConfig;
use crate::core::LicenseDetector;
use crate::web::WebUI;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, port: u16) -> Result<()> {
    let mut config = SlicenseConfig::load(&path)?;
    config.web.port = port;

    println!("{}: {}", i18n::t("web.starting").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let web = WebUI::new(config);
    web.start(&project)?;

    Ok(())
}
