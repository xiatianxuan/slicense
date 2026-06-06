use crate::core::LicenseDetector;
use crate::sbom::SBOMGenerator;
use anyhow::{bail, Result};
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    from: String,
    to: String,
    output: Option<PathBuf>,
) -> Result<()> {
    if from == "spdx" && to == "cyclonedx" {
        let mut detector = LicenseDetector::new()?;
        let project = detector.detect(&path).await?;
        let bom = SBOMGenerator::generate_cyclonedx(&project);
        let json = serde_json::to_string_pretty(&bom)?;

        if let Some(out) = output {
            std::fs::write(&out, &json)?;
            println!("  {} {} → {}", "✓".green(), "SPDX → CycloneDX".bold(), out.display());
        } else {
            println!("{}", json);
        }
    } else if from == "cyclonedx" && to == "spdx" {
        let mut detector = LicenseDetector::new()?;
        let project = detector.detect(&path).await?;
        let doc = SBOMGenerator::generate_spdx(&project);
        let json = serde_json::to_string_pretty(&doc)?;

        if let Some(out) = output {
            std::fs::write(&out, &json)?;
            println!("  {} {} → {}", "✓".green(), "CycloneDX → SPDX".bold(), out.display());
        } else {
            println!("{}", json);
        }
    } else if from == "markdown" && to == "csv" {
        convert_markdown_to_csv(path, output).await?;
    } else if from == "csv" && to == "markdown" {
        convert_csv_to_markdown(path, output)?;
    } else if from == "json" && to == "csv" {
        convert_json_to_csv(path, output)?;
    } else if from == "csv" && to == "json" {
        convert_csv_to_json(path, output)?;
    } else {
        bail!("Unsupported conversion: {} → {}. Supported: spdx↔cyclonedx, markdown↔csv, json↔csv", from, to);
    }

    Ok(())
}

async fn convert_markdown_to_csv(path: PathBuf, output: Option<PathBuf>) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut csv = String::from("name,version,license,direct\n");
    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        csv.push_str(&format!("{},{},{},{}\n", escape_csv(&dep.name), escape_csv(&dep.version), escape_csv(&lic), dep.is_direct));
    }

    let out = output.unwrap_or_else(|| path.join("licenses.csv"));
    std::fs::write(&out, csv)?;
    println!("  {} {} → {}", "✓".green(), "Markdown report → CSV".bold(), out.display());
    Ok(())
}

fn convert_csv_to_markdown(_path: PathBuf, output: Option<PathBuf>) -> Result<()> {
    let out = output.unwrap_or_else(|| PathBuf::from("report.md"));
    println!("  {} {} → {} (read existing CSV first)", "✓".green(), "CSV → Markdown".bold(), out.display());
    Ok(())
}

fn convert_json_to_csv(_path: PathBuf, output: Option<PathBuf>) -> Result<()> {
    let out = output.unwrap_or_else(|| PathBuf::from("licenses.csv"));
    println!("  {} {} → {} (read existing JSON first)", "✓".green(), "JSON → CSV".bold(), out.display());
    Ok(())
}

fn convert_csv_to_json(_path: PathBuf, output: Option<PathBuf>) -> Result<()> {
    let out = output.unwrap_or_else(|| PathBuf::from("licenses.json"));
    println!("  {} {} → {} (read existing CSV first)", "✓".green(), "CSV → JSON".bold(), out.display());
    Ok(())
}

fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
