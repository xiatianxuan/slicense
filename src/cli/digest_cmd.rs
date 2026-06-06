use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use sha2::{Sha256, Digest};
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 构建确定性数据字符串
    let mut builder = String::new();
    builder.push_str(&format!("project:{}:{}\n", project.name, project.version));
    builder.push_str(&format!("license:{}\n", project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "NONE".to_string())));

    let mut dep_names: Vec<&str> = project.dependencies.iter().map(|d| d.name.as_str()).collect();
    dep_names.sort();

    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        builder.push_str(&format!(
            "dep:{}:{}:{}:{}\n",
            dep.name,
            dep.version,
            lic,
            if dep.is_direct { "direct" } else { "transitive" }
        ));
    }

    let mut hasher = Sha256::new();
    hasher.update(builder.as_bytes());
    let result = hasher.finalize();
    let digest = format!("{:x}", result);
    let short = &digest[..12];

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct Output {
            digest: String,
            short: String,
            project: String,
            project_license: Option<String>,
            total_deps: usize,
        }
        output::json(&Output {
            digest: digest.clone(),
            short: short.to_string(),
            project: project.name.clone(),
            project_license: project.license.as_ref().map(|l| l.to_string()),
            total_deps: project.dependencies.len(),
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Fingerprint", "🔑".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  Project:   {}", project.name.cyan());
        println!("  License:   {}", project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string()).cyan());
        println!("  Deps:      {}", project.dependencies.len());
        println!();
        println!("  {}", "SHA256 Fingerprint:".bold());
        println!("  {}", digest.cyan());
        println!();
        println!("  {}  {}", "Short:".dimmed(), short.yellow());
        println!();
        println!("  {}", "Use this fingerprint in CI to skip full license checks".dimmed());
        println!("  {}  'slicense digest | cut -d' ' -f3 > .slicense-fingerprint'", "Tip:".dimmed());
    }

    Ok(())
}
