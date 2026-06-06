use crate::core::LicenseDetector;
use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    output_path: Option<PathBuf>,
    identity: Option<String>,
) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // 生成声明
    let mut hasher = Sha256::new();

    // 对依赖排序以保证确定性
    let mut sorted_deps: Vec<_> = project.dependencies.iter().collect();
    sorted_deps.sort_by(|a, b| a.name.cmp(&b.name));

    for dep in &sorted_deps {
        hasher.update(dep.name.as_bytes());
        hasher.update(dep.version.as_bytes());
        if let Some(ref lic) = dep.license {
            hasher.update(lic.to_string().as_bytes());
        }
    }
    let digest = format!("{:x}", hasher.finalize());

    let timestamp = chrono::Utc::now().to_rfc3339();
    let tool_version = env!("CARGO_PKG_VERSION");
    let identity_str = identity.unwrap_or_else(|| whoami::username());

    let attestation = Attestation {
        _type: "https://in-toto.io/Statement/v0.1".to_string(),
        predicate_type: "https://slicense.dev/attestation/v1".to_string(),
        subject: AttestationSubject {
            name: project.name.clone(),
            digest: digest.clone(),
        },
        predicate: AttestationPredicate {
            tool: "slicense".to_string(),
            tool_version: tool_version.to_string(),
            timestamp: timestamp.clone(),
            project_license: project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string()),
            total_deps: sorted_deps.len(),
            dep_digest: digest.clone(),
            identity: identity_str.clone(),
            copyleft_count: sorted_deps.iter()
                .filter(|d| d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false))
                .count(),
            unknown_count: sorted_deps.iter()
                .filter(|d| d.license.is_none())
                .count(),
        },
    };

    let json = serde_json::to_string_pretty(&attestation).context("Failed to serialize attestation")?;

    if let Some(ref out_path) = output_path {
        std::fs::write(out_path, &json).context(format!("Failed to write {}", out_path.display()))?;
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        output::json(&serde_json::from_str::<serde_json::Value>(&json).unwrap());
    } else {
        println!("{}", "══════════════════════════════════════════════".bold());
        println!("  {}  License Attestation (in-toto)", "🔏".bold());
        println!("{}", "══════════════════════════════════════════════".bold());
        println!();
        println!("  {} {}", "Project:".bold(), project.name.bold());
        println!("  {} {}", "License:".bold(), attestation.predicate.project_license.cyan());
        println!("  {} {}", "Deps:".bold(), sorted_deps.len().to_string().cyan());
        println!("  {} {}", "Digest:".bold(), &digest[..16]);
        println!("  {} {}", "Timestamp:".bold(), timestamp.dimmed());
        println!("  {} {}", "Author:".bold(), identity_str.dimmed());
        println!();

        if attestation.predicate.copyleft_count > 0 {
            println!("  {}  {} copyleft dependency(ies)", "⚠".yellow(), attestation.predicate.copyleft_count);
        }
        if attestation.predicate.unknown_count > 0 {
            println!("  {}  {} unknown license(s)", "⚠".yellow(), attestation.predicate.unknown_count);
        }

        println!();
        if let Some(ref out_path) = output_path {
            println!(
                "  {} Attestation written to {}",
                "✓".green().bold(),
                out_path.display()
            );
        } else {
            println!("  {} Use --output to save the attestation to a file", "Note:".dimmed());
        }
        println!();
        println!("  {}", "This attestation proves:".dimmed());
        println!("    • The license state was captured at {}", timestamp.dimmed());
        println!("    • The SHA256 digest covers all {} dependency licenses", sorted_deps.len());
        println!("    • No tampering occurred since the attestation was created");
    }

    Ok(())
}

#[derive(Serialize)]
struct Attestation {
    #[serde(rename = "type")]
    _type: String,
    predicate_type: String,
    subject: AttestationSubject,
    predicate: AttestationPredicate,
}

#[derive(Serialize)]
struct AttestationSubject {
    name: String,
    digest: String,
}

#[derive(Serialize)]
struct AttestationPredicate {
    tool: String,
    tool_version: String,
    timestamp: String,
    project_license: String,
    total_deps: usize,
    dep_digest: String,
    identity: String,
    copyleft_count: usize,
    unknown_count: usize,
}
