use crate::core::LicenseDetector;
use crate::audit::LicenseAuditor;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    save: bool,
    compare: Option<PathBuf>,
    snapshot: PathBuf,
) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    if save {
        LicenseAuditor::save_snapshot(&project, &snapshot)?;
        println!("✓ {}: {}", i18n::t("audit.snapshot_saved").green(), snapshot.display());
    } else if let Some(snapshot_path) = compare {
        let report = LicenseAuditor::compare(&snapshot_path, &project)?;

        println!("{}", format!("=== {} ===", i18n::t("audit.report")).bold().green());
        println!("{}: {}", i18n::t("audit.old_snapshot"), report.old_timestamp);
        println!("{}: {}", i18n::t("audit.new_scan"), report.new_timestamp);
        println!();

        if !report.has_changes {
            println!("{}", format!("✓ {}", i18n::t("audit.no_changes")).green().bold());
        } else {
            if !report.added.is_empty() {
                println!("{}", i18n::t("audit.added").green().bold());
                for entry in &report.added {
                    println!("  + {} [{}]", entry.name.green(), entry.new_license);
                }
                println!();
            }
            if !report.removed.is_empty() {
                println!("{}", i18n::t("audit.removed").red().bold());
                for entry in &report.removed {
                    println!("  - {} [{}]", entry.name.red(), entry.old_license);
                }
                println!();
            }
            if !report.changed.is_empty() {
                println!("{}", i18n::t("audit.changed").yellow().bold());
                for entry in &report.changed {
                    println!("  ~ {} [{} -> {}]", entry.name.yellow(), entry.old_license, entry.new_license);
                }
                println!();
            }
            println!("{}: {} {}", i18n::t("audit.unchanged"), report.unchanged.len(), i18n::t("common.dependencies"));
        }
    } else {
        LicenseAuditor::save_snapshot(&project, &snapshot)?;
        println!("✓ {}: {}", i18n::t("audit.snapshot_saved").green(), snapshot.display());
        println!("  Use --compare <snapshot> to compare with this snapshot later");
    }

    Ok(())
}
