use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(path: PathBuf, sbom_path: Option<PathBuf>) -> Result<()> {
    let sbom_file = sbom_path.unwrap_or_else(|| {
        if path.join("bom.spdx.json").exists() { path.join("bom.spdx.json") }
        else if path.join("sbom.spdx.json").exists() { path.join("sbom.spdx.json") }
        else if path.join("bom.json").exists() { path.join("bom.json") }
        else { path.join("bom.spdx.json") }
    });

    if !sbom_file.exists() {
        anyhow::bail!("SBOM file not found: {}", sbom_file.display());
    }

    let content = std::fs::read_to_string(&sbom_file)
        .context(format!("Failed to read {}", sbom_file.display()))?;

    let parsed: serde_json::Value = serde_json::from_str(&content)
        .context("Invalid JSON")?;

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut package_count = 0usize;

    // 检测格式
    let format = if parsed.get("spdxVersion").is_some() || parsed.get("packages").is_some() {
        "SPDX"
    } else if parsed.get("bomFormat").is_some() || parsed.get("components").is_some() {
        "CycloneDX"
    } else {
        errors.push("Unrecognized SBOM format — expected SPDX or CycloneDX".to_string());
        "Unknown"
    };

    if format == "SPDX" {
        // SPDX 验证
        if parsed.get("spdxVersion").is_none() {
            errors.push("Missing required field: spdxVersion".to_string());
        }
        if parsed.get("name").is_none() {
            warnings.push("Missing field: name (recommended)".to_string());
        }
        if let Some(packages) = parsed.get("packages").and_then(|v| v.as_array()) {
            package_count = packages.len();
            for pkg in packages {
                if pkg.get("packageName").is_none() && pkg.get("SPDXID").is_none() {
                    errors.push("Package missing packageName/SPDXID".to_string());
                }
                if pkg.get("licenseConcluded").is_none() && pkg.get("licenseDeclared").is_none() {
                    warnings.push(format!("Package '{}' missing license declaration",
                        pkg.get("packageName").and_then(|v| v.as_str()).unwrap_or("unknown")));
                }
            }
        } else {
            errors.push("Missing required field: packages (array)".to_string());
        }
    } else if format == "CycloneDX" {
        if parsed.get("bomFormat").is_none() {
            errors.push("Missing required field: bomFormat".to_string());
        }
        if let Some(components) = parsed.get("components").and_then(|v| v.as_array()) {
            package_count = components.len();
            for comp in components {
                if comp.get("name").is_none() {
                    errors.push("Component missing name".to_string());
                }
                if comp.get("licenses").is_none() && comp.get("license").is_none() {
                    warnings.push(format!("Component '{}' missing license info",
                        comp.get("name").and_then(|v| v.as_str()).unwrap_or("unknown")));
                }
            }
        }
    }

    let passed = errors.is_empty();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct SbomValidOutput {
            passed: bool,
            file: String,
            format: String,
            package_count: usize,
            errors: Vec<String>,
            warnings: Vec<String>,
        }
        output::json(&SbomValidOutput {
            passed,
            file: sbom_file.display().to_string(),
            format: format.to_string(),
            package_count,
            errors,
            warnings,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  SBOM Validation", "🔎".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  File:     {}", sbom_file.display());
        println!("  Format:   {}", format.cyan());
        println!("  Packages: {}", package_count);
        println!();

        if errors.is_empty() && warnings.is_empty() {
            println!("  {} SBOM is valid!", "✅".green().bold());
        } else {
            if !errors.is_empty() {
                println!("  {}:", "Errors".red().bold());
                for e in &errors { println!("    ✗ {}", e); }
            }
            if !warnings.is_empty() {
                println!();
                println!("  {}:", "Warnings".yellow().bold());
                for w in &warnings { println!("    ⚠ {}", w); }
            }
        }
    }

    if !passed { std::process::exit(1); }
    Ok(())
}
