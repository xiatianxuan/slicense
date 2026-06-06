use crate::core::LicenseDetector;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let mut permissive = 0usize;
    let mut weak_copyleft = 0usize;
    let mut strong_copyleft = 0usize;
    let mut network_copyleft = 0usize;
    let mut public_domain = 0usize;
    let mut unknown = 0usize;
    let mut other = 0usize;

    let mut flagged: Vec<ClassifiedDep> = Vec::new();

    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        let category = classify_license(dep.license.as_ref());

        match category.as_str() {
            "permissive" => permissive += 1,
            "weak_copyleft" => weak_copyleft += 1,
            "strong_copyleft" => strong_copyleft += 1,
            "network_copyleft" => network_copyleft += 1,
            "public_domain" => public_domain += 1,
            "unknown" => unknown += 1,
            _ => other += 1,
        }

        let risk_score = match category.as_str() {
            "network_copyleft" => 3,
            "strong_copyleft" => 3,
            "weak_copyleft" => 2,
            "unknown" => 1,
            _ => 0,
        };

        if risk_score > 0 {
            flagged.push(ClassifiedDep {
                package: dep.name.clone(),
                version: dep.version.clone(),
                license: lic.clone(),
                category: category.clone(),
                risk_score,
            });
        }
    }

    let total = project.dependencies.len();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ClassifyOutput {
            total_deps: usize,
            permissive: usize,
            weak_copyleft: usize,
            strong_copyleft: usize,
            network_copyleft: usize,
            public_domain: usize,
            unknown: usize,
            other: usize,
            flagged: Vec<ClassifiedDep>,
        }
        output::json(&ClassifyOutput {
            total_deps: total,
            permissive,
            weak_copyleft,
            strong_copyleft,
            network_copyleft,
            public_domain,
            unknown,
            other,
            flagged,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Classification", "📊".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();

        if total > 0 {
            println!("  {}", "Distribution:".bold());
            print_bar("Permissive       ", permissive, total, "green");
            print_bar("Weak Copyleft    ", weak_copyleft, total, "yellow");
            print_bar("Strong Copyleft  ", strong_copyleft, total, "red");
            print_bar("Network Copyleft ", network_copyleft, total, "red");
            print_bar("Public Domain    ", public_domain, total, "blue");
            print_bar("Other            ", other, total, "dimmed");
            print_bar("Unknown          ", unknown, total, "yellow");
            println!();

            if !flagged.is_empty() {
                println!("  {}  {} flagged dependency(s)", "⚠".yellow().bold(), flagged.len());
                println!();
                for f in &flagged {
                    let icon = match f.risk_score {
                        3 => "⛓".red(),
                        2 => "⚠".yellow(),
                        _ => "?".dimmed(),
                    };
                    println!(
                        "  {} {:25} {:15} {}",
                        icon,
                        f.package.bold(),
                        f.license.dimmed(),
                        f.category.cyan()
                    );
                }
            }
        } else {
            println!("  No dependencies found");
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct ClassifiedDep {
    package: String,
    version: String,
    license: String,
    category: String,
    risk_score: u8,
}

fn classify_license(lic: Option<&LicenseType>) -> String {
    let Some(lt) = lic else {
        return "unknown".to_string();
    };
    match lt {
        LicenseType::Mit
        | LicenseType::Apache2
        | LicenseType::Bsd2
        | LicenseType::Bsd3
        | LicenseType::Isc
        | LicenseType::Zlib
        | LicenseType::Bsl1
        | LicenseType::ZeroBsd => "permissive".to_string(),
        LicenseType::Lgpl2 | LicenseType::Lgpl3 | LicenseType::Mpl2 | LicenseType::Epl2 => {
            "weak_copyleft".to_string()
        }
        LicenseType::Gpl2 | LicenseType::Gpl3 | LicenseType::Osl3 => "strong_copyleft".to_string(),
        LicenseType::Agpl3 => "network_copyleft".to_string(),
        LicenseType::Unlicense | LicenseType::Cc0 => "public_domain".to_string(),
        _ => "other".to_string(),
    }
}

fn print_bar(label: &str, count: usize, total: usize, color: &str) {
    let pct = if total > 0 { count as f64 / total as f64 * 100.0 } else { 0.0 };
    let bar_len = (pct / 4.0).round() as usize;
    let bar = "█".repeat(bar_len);
    let colored_bar = match color {
        "green" => bar.green(),
        "yellow" => bar.yellow(),
        "red" => bar.red(),
        "blue" => bar.blue(),
        _ => bar.dimmed(),
    };
    let count_str = format!("{:3} {:>5.1}%", count, pct);
    println!(
        "  {}  {:20} {}",
        label.dimmed(),
        colored_bar,
        count_str,
    );
}
