use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    output: Option<PathBuf>,
    auto_approve: bool,
) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    if project.dependencies.is_empty() {
        anyhow::bail!("No dependencies found to review");
    }

    let total = project.dependencies.len();
    let mut reviewed: Vec<ReviewEntry> = Vec::new();

    if !matches!(output::format(), output::OutputFormat::Json) {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Review Wizard", "📋".bold());
        println!("  {} dependencies to review", total);
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  {}", "Commands:".bold());
        println!("    {} = approve license", "a".green());
        println!("    {} = reject/flag license", "r".red());
        println!("    {} = skip for now", "s".dimmed());
        println!("    {} = show more info", "i".cyan());
        println!("    {} = quit (save progress)", "q".yellow());
        println!();
    }

    for (i, dep) in project.dependencies.iter().enumerate() {
        let license = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        let is_copyleft = dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false);

        if !matches!(output::format(), output::OutputFormat::Json) {
            println!(
                "  [{}/{}] {:30} v{:12} [{}]",
                i + 1,
                total,
                dep.name.bold(),
                dep.version.cyan(),
                if is_copyleft { license.red() } else { license.green() }
            );

            if let Some(ref desc) = dep.description {
                println!("         {}", desc.dimmed());
            }
            if let Some(ref repo) = dep.repository {
                println!("         {}", repo.dimmed());
            }
        }

        let status = if auto_approve {
            if is_copyleft {
                ReviewStatus::Flagged
            } else {
                ReviewStatus::Approved
            }
        } else {
            prompt_user(&dep.name, &license, is_copyleft)?
        };

        reviewed.push(ReviewEntry {
            package: dep.name.clone(),
            version: dep.version.clone(),
            license: license.clone(),
            repository: dep.repository.clone().unwrap_or_default(),
            is_copyleft,
            status: status.to_string(),
        });

        if !matches!(output::format(), output::OutputFormat::Json) {
            match status {
                ReviewStatus::Approved => println!("         {} Approved", "✓".green()),
                ReviewStatus::Flagged => println!("         {} Flagged", "⚠".yellow()),
                ReviewStatus::Skipped => println!("         {} Skipped", "−".dimmed()),
                ReviewStatus::Quit => {
                    println!("         {} Quit (progress saved)", "⏹".yellow());
                    break;
                }
            }
            println!();
        }
    }

    // 统计
    let approved = reviewed.iter().filter(|r| r.status == "approved").count();
    let flagged = reviewed.iter().filter(|r| r.status == "flagged").count();
    let skipped = reviewed.iter().filter(|r| r.status == "skipped").count();

    // 输出
    if let Some(out_path) = output {
        let report = generate_report(&reviewed, &project.name, approved, flagged, skipped);
        std::fs::write(&out_path, &report)?;
        if !matches!(output::format(), output::OutputFormat::Json) {
            println!("  {} Report saved to {}", "✓".green().bold(), out_path.display());
        }
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ReviewOutput {
            project: String,
            total: usize,
            approved: usize,
            flagged: usize,
            skipped: usize,
            results: Vec<ReviewEntry>,
        }
        output::json(&ReviewOutput {
            project: project.name.clone(),
            total: reviewed.len(),
            approved,
            flagged,
            skipped,
            results: reviewed,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  Review Summary", "📋".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!("  Total:    {}", reviewed.len());
        println!("  {} {}", "✓ Approved:".green(), approved);
        println!("  {} {}", "⚠ Flagged: ".yellow(), flagged);
        println!("  {} {}", "− Skipped:  ".dimmed(), skipped);
        let pass_rate = if reviewed.len() > 0 {
            approved as f64 / reviewed.len() as f64 * 100.0
        } else {
            100.0
        };
        println!("  Pass rate: {:.1}%", pass_rate);

        if flagged > 0 && !auto_approve {
            println!();
            println!("  {} {} flagged license(s) — review manually", "⚠".yellow(), flagged);
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct ReviewEntry {
    package: String,
    version: String,
    license: String,
    repository: String,
    is_copyleft: bool,
    status: String,
}

enum ReviewStatus {
    Approved,
    Flagged,
    Skipped,
    Quit,
}

impl ReviewStatus {
    fn to_string(&self) -> String {
        match self {
            ReviewStatus::Approved => "approved".to_string(),
            ReviewStatus::Flagged => "flagged".to_string(),
            ReviewStatus::Skipped => "skipped".to_string(),
            ReviewStatus::Quit => "quit".to_string(),
        }
    }
}

fn prompt_user(name: &str, license: &str, is_copyleft: bool) -> Result<ReviewStatus> {
    loop {
        print!("    [{}] ", if is_copyleft { "a/r/s/q".yellow() } else { "a/r/s/q".dimmed() });
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim().to_lowercase();

        match input.as_str() {
            "a" | "" => return Ok(ReviewStatus::Approved),
            "r" => return Ok(ReviewStatus::Flagged),
            "s" => return Ok(ReviewStatus::Skipped),
            "q" => return Ok(ReviewStatus::Quit),
            "i" => {
                println!("         Package: {}", name);
                println!("         License: {}", license);
                if is_copyleft {
                    println!("         Type:    {} (copyleft — may impose restrictions)", "⛓".red());
                } else {
                    println!("         Type:    {} (permissive)", "✓".green());
                }
                println!("         {}  https://spdx.org/licenses/{}.html", "🔗".dimmed(), license);
            }
            _ => {
                println!("         {} Invalid input. Use a=approve, r=reject, s=skip, i=info, q=quit", "✗".red());
            }
        }
    }
}

fn generate_report(
    entries: &[ReviewEntry],
    project_name: &str,
    approved: usize,
    flagged: usize,
    skipped: usize,
) -> String {
    let mut report = String::new();
    report.push_str(&format!("# License Review Report — {}\n\n", project_name));
    report.push_str(&format!("- **Date**: {}\n", chrono::Utc::now().format("%Y-%m-%d %H:%M UTC")));
    report.push_str(&format!("- **Total reviewed**: {}\n", entries.len()));
    report.push_str(&format!("- **Approved**: {}\n", approved));
    report.push_str(&format!("- **Flagged**: {}\n", flagged));
    report.push_str(&format!("- **Skipped**: {}\n", skipped));
    report.push_str("\n---\n\n");

    report.push_str("## Results\n\n");
    report.push_str("| Package | Version | License | Status |\n");
    report.push_str("|---------|---------|---------|--------|\n");

    for entry in entries {
        let status_icon = match entry.status.as_str() {
            "approved" => "✅",
            "flagged" => "⚠️",
            "skipped" => "⏭️",
            _ => "❓",
        };
        report.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            entry.package, entry.version, entry.license, status_icon
        ));
    }

    report.push_str("\n---\n");
    report.push_str("\n_Generated by [slicense](https://github.com/license/slicense)_\n");

    report
}
