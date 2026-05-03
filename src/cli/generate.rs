use crate::core::LicenseGenerator;
use crate::i18n;
use anyhow::Result;
use chrono::Datelike;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(
    license: String,
    author: String,
    year: Option<String>,
    project: Option<String>,
    output: PathBuf,
    template: Option<PathBuf>,
) -> Result<()> {
    let generator = LicenseGenerator::new();

    if let Some(template_path) = template {
        let template_content = std::fs::read_to_string(&template_path)?;
        let current_year = chrono::Utc::now().year().to_string();
        let year = year.as_deref().unwrap_or(&current_year);
        let content = template_content
            .replace("{{author}}", &author)
            .replace("{{year}}", year)
            .replace("{{project}}", project.as_deref().unwrap_or(""));
        std::fs::write(&output, content)?;
    } else {
        generator.generate(
            &license,
            author.as_str(),
            year.as_deref(),
            project.as_deref(),
            &output,
        )?;
    }

    println!("{}", format!("✓ {}", i18n::t("generate.success")).green().bold());
    println!("  {}: {}", i18n::t("common.output"), output.display());

    let readme_section = LicenseGenerator::generate_readme_section(&license);
    println!("\n{}:", i18n::t("generate.readme_section").bold());
    println!("{}", readme_section);

    Ok(())
}
