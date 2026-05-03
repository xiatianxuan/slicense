use crate::core::LicenseDetector;
use crate::sbom::SBOMGenerator;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, format: String, output: Option<PathBuf>) -> Result<()> {
    println!("{}: {}", i18n::t("sbom.generating").cyan(), path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    match format.to_lowercase().as_str() {
        "spdx" => {
            if let Some(output_path) = output {
                SBOMGenerator::export_spdx(&project, &output_path)?;
                println!("{}", format!("✓ {}", i18n::t("sbom.generated")).green().bold());
                println!("  {}: {}", i18n::t("common.output"), output_path.display());
            } else {
                let doc = SBOMGenerator::generate_spdx(&project);
                let json = serde_json::to_string_pretty(&doc)?;
                println!("{}", json);
            }
        }
        "cyclonedx" => {
            if let Some(output_path) = output {
                SBOMGenerator::export_cyclonedx(&project, &output_path)?;
                println!("{}", format!("✓ {}", i18n::t("sbom.generated")).green().bold());
                println!("  {}: {}", i18n::t("common.output"), output_path.display());
            } else {
                let bom = SBOMGenerator::generate_cyclonedx(&project);
                let json = serde_json::to_string_pretty(&bom)?;
                println!("{}", json);
            }
        }
        _ => {
            anyhow::bail!("{}: {}. Use spdx or cyclonedx", i18n::t("error.unsupported_sbom_format"), format);
        }
    }

    Ok(())
}
