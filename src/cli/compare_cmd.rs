use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(license1: String, license2: String, _path: Option<PathBuf>) -> Result<()> {
    let lt1 = LicenseType::from_str(&license1);
    let lt2 = LicenseType::from_str(&license2);

    let info1 = get_detailed_info(&lt1);
    let info2 = get_detailed_info(&lt2);

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct CompareOutput {
            license1: DetailInfo,
            license2: DetailInfo,
            compatible: bool,
        }
        output::json(&CompareOutput {
            license1: info1.clone(),
            license2: info2.clone(),
            compatible: lt1.is_permissive() || lt2.is_permissive() || lt1 == lt2,
        });
    } else {
        let w1 = 35;
        let w2 = 35;

        println!("{}", "═══════════════════════════════════════════════════════════════════".bold());
        println!("  {}  {} vs {}", "⚖️".bold(), lt1.to_string().bold(), lt2.to_string().bold());
        println!("{}", "═══════════════════════════════════════════════════════════════════".bold());
        println!();

        // Header
        println!("  {:w1$}  {:w2$}", lt1.to_string().cyan().bold(), lt2.to_string().cyan().bold());
        println!("  {:w1$}  {:w2$}", info1.category, info2.category);
        println!();

        println!("  {}", "─".repeat(70).dimmed());

        // Side-by-side comparison
        compare_row("Commercial use", &info1.allows, &info2.allows, "Commercial use");
        compare_row("Modification", &info1.allows, &info2.allows, "Modification");
        compare_row("Distribution", &info1.allows, &info2.allows, "Distribution");
        compare_row("Sublicense", &info1.allows, &info2.allows, "Sublicense");
        compare_row("Patent grant", &info1.allows, &info2.allows, "Patent grant");

        println!("  {}", "─".repeat(70).dimmed());

        compare_row("Include notice", &info1.requires, &info2.requires, "Include notice");
        compare_row("Disclose source", &info1.requires, &info2.requires, "Disclose source");
        compare_row("State changes", &info1.requires, &info2.requires, "State changes");
        compare_row("Same license", &info1.requires, &info2.requires, "Same license");
        compare_row("Network disclosure", &info1.requires, &info2.requires, "Network disclosure");

        println!("  {}", "─".repeat(70).dimmed());

        println!();
        println!("  {}:", "Key differences".bold());

        let mut diffs = Vec::new();
        if lt1.is_copyleft() != lt2.is_copyleft() {
            let (cp, per) = if lt1.is_copyleft() { (&lt1, &lt2) } else { (&lt2, &lt1) };
            diffs.push(format!("  • {} is copyleft, {} is permissive", cp, per));
        }
        if info1.requires.contains(&"Disclose source".to_string()) && !info2.requires.contains(&"Disclose source".to_string()) {
            diffs.push(format!("  • {} requires source disclosure, {} does not", lt1, lt2));
        }
        if info1.requires.contains(&"Network disclosure".to_string()) && !info2.requires.contains(&"Network disclosure".to_string()) {
            diffs.push(format!("  • {} requires network source disclosure, {} does not", lt1, lt2));
        }
        if info1.allows.contains(&"Patent grant".to_string()) && !info2.allows.contains(&"Patent grant".to_string()) {
            diffs.push(format!("  • {} includes an express patent grant, {} does not", lt1, lt2));
        }

        if diffs.is_empty() {
            println!("  {}", "These licenses are functionally very similar".green());
        } else {
            for d in &diffs {
                println!("  {}", d.yellow());
            }
        }

        println!();
        println!("  {}:", "Compatibility".bold());
        let compat = lt1.is_permissive() || lt2.is_permissive() || lt1 == lt2;
        if compat {
            println!("    {} These licenses can generally be combined", "✅".green());
        } else {
            println!("    {} Both are copyleft — combining them may be problematic", "⚠️".yellow());
        }
    }

    Ok(())
}

#[derive(Serialize, Clone)]
struct DetailInfo {
    name: String,
    category: String,
    allows: Vec<String>,
    requires: Vec<String>,
    forbids: Vec<String>,
}

fn get_detailed_info(lt: &LicenseType) -> DetailInfo {
    match lt {
        LicenseType::Mit => DetailInfo { name: "MIT".into(), category: "✓ Permissive".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into()], requires: vec!["Include notice".into()], forbids: vec![] },
        LicenseType::Apache2 => DetailInfo { name: "Apache-2.0".into(), category: "✓ Permissive".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into(), "Patent grant".into()], requires: vec!["Include notice".into(), "State changes".into()], forbids: vec![] },
        LicenseType::Gpl3 => DetailInfo { name: "GPL-3.0".into(), category: "⛓ Strong Copyleft".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into()], requires: vec!["Include notice".into(), "Disclose source".into(), "State changes".into(), "Same license".into()], forbids: vec![] },
        LicenseType::Agpl3 => DetailInfo { name: "AGPL-3.0".into(), category: "⛓ Strongest Copyleft".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into()], requires: vec!["Include notice".into(), "Disclose source".into(), "State changes".into(), "Same license".into(), "Network disclosure".into()], forbids: vec![] },
        LicenseType::Lgpl3 => DetailInfo { name: "LGPL-3.0".into(), category: "🔗 Weak Copyleft".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into()], requires: vec!["Include notice".into(), "Disclose source (library)".into(), "Same license (library)".into()], forbids: vec![] },
        LicenseType::Bsd3 => DetailInfo { name: "BSD-3-Clause".into(), category: "✓ Permissive".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into()], requires: vec!["Include notice".into()], forbids: vec![] },
        LicenseType::Unlicense => DetailInfo { name: "Unlicense".into(), category: "🌐 Public Domain".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into()], requires: vec![], forbids: vec![] },
        LicenseType::Cc0 => DetailInfo { name: "CC0-1.0".into(), category: "🌐 Public Domain".into(), allows: vec!["Commercial use".into(), "Modification".into(), "Distribution".into(), "Sublicense".into()], requires: vec![], forbids: vec![] },
        _ => DetailInfo { name: lt.to_string(), category: "❓ Custom/Other".into(), allows: vec![], requires: vec!["Review full text".into()], forbids: vec![] },
    }
}

fn compare_row(_label: &str, a: &[String], b: &[String], keyword: &str) {
    let has_a = a.iter().any(|s| s.contains(keyword));
    let has_b = b.iter().any(|s| s.contains(keyword));
    let icon_a = if has_a { "✓".green() } else { "✗".red() };
    let icon_b = if has_b { "✓".green() } else { "✗".red() };
    let text_a = format!("{} {}", icon_a, if has_a { "Yes" } else { "No" });
    let text_b = format!("{} {}", icon_b, if has_b { "Yes" } else { "No" });
    println!("  {:20}  {:35}  {}", "", text_a, text_b);
}
