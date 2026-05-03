use crate::config::SlicenseConfig;
use crate::core::LicenseDetector;
use crate::ci::CiRunner;
use crate::core::CompatibilityChecker;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, _format: Option<String>, ci: bool) -> Result<()> {
    let config = SlicenseConfig::load(&path)?;

    println!("{}: {}", i18n::t("common.scanning").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    if ci {
        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&project)?;
        let ci_runner = CiRunner::new(config.clone());
        let result = ci_runner.run_check(&project, &report)?;
        ci_runner.print_result(&result);

        if !result.success {
            std::process::exit(1);
        }
    } else {
        println!("\n{}", format!("=== {} ===", i18n::t("detect.results")).bold().green());
        println!("{}: {} v{}", i18n::t("common.project").bold(), project.name, project.version);
        if let Some(license) = &project.license {
            println!("{}: {}", i18n::t("common.license").bold(), license.to_string().cyan());
        }

        let direct_count = project.dependencies.iter().filter(|d| d.is_direct).count();
        let transitive_count = project.dependencies.len() - direct_count;

        println!("\n{}:", i18n::t("common.dependencies").bold());
        println!("  {}: {}", i18n::t("common.direct"), direct_count.to_string().yellow());
        println!("  {}: {}", i18n::t("common.transitive"), transitive_count.to_string().yellow());
        println!("  {}: {}", i18n::t("common.total"), project.dependencies.len().to_string().yellow());

        println!("\n{}:", i18n::t("detect.dep_details").bold());
        for dep in &project.dependencies {
            let dep_type = if dep.is_direct { i18n::t("common.direct") } else { i18n::t("common.transitive") };
            let license_str = match &dep.license {
                Some(l) => l.to_string().green().to_string(),
                None => "UNKNOWN".red().to_string(),
            };
            println!("  {} v{} [{}] - {}", dep.name, dep.version, dep_type, license_str);
        }
    }

    Ok(())
}
