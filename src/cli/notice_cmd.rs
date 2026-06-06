use crate::package_manager;
use crate::compliance::ComplianceGenerator;
use crate::i18n;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    notice_type: String,
    author: Option<String>,
    output: Option<PathBuf>,
) -> Result<()> {
    let project = package_manager::parse_project(&path)?;

    match notice_type.as_str() {
        "notice" => {
            if let Some(output_path) = output {
                ComplianceGenerator::export_notice(&project, &output_path)?;
                println!("{}", format!("✓ NOTICE file generated!").green().bold());
                println!("  {}: {}", i18n::t("common.output"), output_path.display());
            } else {
                println!("{}", ComplianceGenerator::generate_notice(&project));
            }
        }
        "third-party" => {
            let author = author.unwrap_or_else(|| "Project Authors".to_string());
            if let Some(output_path) = output {
                ComplianceGenerator::export_third_party(&project, &author, &output_path)?;
                println!("{}", "✓ THIRD-PARTY-NOTICES file generated!".green().bold());
                println!("  {}: {}", i18n::t("common.output"), output_path.display());
            } else {
                println!("{}", ComplianceGenerator::generate_third_party(&project, &author));
            }
        }
        _ => {
            anyhow::bail!("Unknown notice type: '{}'. Use 'notice' or 'third-party'", notice_type);
        }
    }

    Ok(())
}
