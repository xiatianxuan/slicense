use crate::config::SlicenseConfig;
use crate::scanner::ProjectScanner;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, depth: usize) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;

    println!("{}: {}", i18n::t("scan.scanning").cyan(), path.display());
    println!("{}: {}", i18n::t("scan.max_depth"), depth);

    let scanner = ProjectScanner::new(config);
    let results = scanner.scan(&path, depth).await?;

    println!("\n{} {} {} {}", i18n::t("scan.found").bold(), results.len(), i18n::t("scan.projects"), "\n");

    for result in &results {
        println!("📁 {}", result.path.display().to_string().bold());
        if let Some(project) = &result.project {
            println!("   {}: {} v{}", i18n::t("common.project"), project.name, project.version);
            if let Some(license) = &project.license {
                println!("   {}: {}", i18n::t("common.license"), license.to_string().cyan());
            }
            println!("   {}: {}", i18n::t("common.dependencies"), project.dependencies.len());
        } else if let Some(error) = &result.error {
            println!("   {}: {}", i18n::t("common.error"), error.red());
        }
        println!();
    }

    Ok(())
}
