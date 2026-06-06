use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

pub fn run(query: Option<String>) -> Result<()> {
    let all = build_spdx_db();

    if let Some(q) = query {
        let q_lower = q.to_lowercase();
        let matches: Vec<_> = all.iter()
            .filter(|entry| {
                entry.id.to_lowercase().contains(&q_lower)
                    || entry.name.to_lowercase().contains(&q_lower)
                    || entry.keywords.iter().any(|k| k.to_lowercase().contains(&q_lower))
            })
            .collect();

        if matches.is_empty() {
            println!("  {} No licenses matching '{}' found", "✗".red(), q);
        } else {
            for entry in matches {
                render_entry(entry)?;
            }
        }
    } else {
        if matches!(output::format(), output::OutputFormat::Json) {
            output::json(&all);
        } else {
            println!("{}", "═ SPDX License Database ══════════════".bold());
            for entry in &all {
                let osi = if entry.osi { "✓ OSI".green() } else { "− OSI".dimmed() };
                let fsf = if entry.fsf { "✓ FSF".green() } else { "− FSF".dimmed() };
                let status = if entry.deprecated { "DEPRECATED".red() } else { "".normal() };
                println!(
                    "  {:20} {:30} {:15} {:15} {}",
                    entry.id.cyan().bold(),
                    entry.name.dimmed(),
                    osi,
                    fsf,
                    status
                );
            }
            println!("  {} licenses in database", all.len());
        }
    }

    Ok(())
}

fn render_entry(entry: &SpdxEntry) -> Result<()> {
    if matches!(output::format(), output::OutputFormat::Json) {
        output::json(&entry);
    } else {
        println!();
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  {}", entry.id.bold(), entry.name);
        println!("{}", "════════════════════════════════════".bold());
        println!("  Category:      {}", entry.category);
        println!("  OSI Approved:  {}", if entry.osi { "✓ Yes".green() } else { "✗ No".red() });
        println!("  FSF Free:      {}", if entry.fsf { "✓ Yes".green() } else { "✗ No".red() });
        println!("  Deprecated:    {}", if entry.deprecated { "⚠ Yes".red() } else { "No".normal() });
        println!("  SPDX URL:      {}", format!("https://spdx.org/licenses/{}.html", entry.id).blue());
        if !entry.keywords.is_empty() {
            println!("  Keywords:      {}", entry.keywords.join(", ").dimmed());
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct SpdxEntry {
    id: String,
    name: String,
    category: String,
    osi: bool,
    fsf: bool,
    deprecated: bool,
    keywords: Vec<String>,
}

fn build_spdx_db() -> Vec<SpdxEntry> {
    vec![
        SpdxEntry { id: "MIT".to_string(), name: "MIT License".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "commercial".to_string(), "patent-unrestricted".to_string()] },
        SpdxEntry { id: "Apache-2.0".to_string(), name: "Apache License 2.0".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "patent-grant".to_string()] },
        SpdxEntry { id: "BSD-2-Clause".to_string(), name: "BSD 2-Clause".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "simplified".to_string()] },
        SpdxEntry { id: "BSD-3-Clause".to_string(), name: "BSD 3-Clause".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "no-endorsement".to_string()] },
        SpdxEntry { id: "GPL-2.0".to_string(), name: "GNU General Public License v2.0".to_string(), category: "Strong Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "strong".to_string()] },
        SpdxEntry { id: "GPL-3.0".to_string(), name: "GNU General Public License v3.0".to_string(), category: "Strong Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "strong".to_string(), "anti-tivo".to_string()] },
        SpdxEntry { id: "LGPL-2.1".to_string(), name: "GNU Lesser General Public License v2.1".to_string(), category: "Weak Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "weak".to_string(), "library".to_string()] },
        SpdxEntry { id: "LGPL-3.0".to_string(), name: "GNU Lesser General Public License v3.0".to_string(), category: "Weak Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "weak".to_string(), "library".to_string()] },
        SpdxEntry { id: "AGPL-3.0".to_string(), name: "GNU Affero General Public License v3.0".to_string(), category: "Network Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "network".to_string(), "saas".to_string()] },
        SpdxEntry { id: "MPL-2.0".to_string(), name: "Mozilla Public License 2.0".to_string(), category: "Weak Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "weak".to_string(), "file-based".to_string()] },
        SpdxEntry { id: "Unlicense".to_string(), name: "The Unlicense".to_string(), category: "Public Domain".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["public-domain".to_string(), "unrestricted".to_string()] },
        SpdxEntry { id: "ISC".to_string(), name: "ISC License".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "short".to_string()] },
        SpdxEntry { id: "Zlib".to_string(), name: "zlib License".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "compression".to_string()] },
        SpdxEntry { id: "CC0-1.0".to_string(), name: "CC0 1.0 Universal".to_string(), category: "Public Domain".to_string(), osi: false, fsf: true, deprecated: false, keywords: vec!["public-domain".to_string(), "creativecommons".to_string()] },
        SpdxEntry { id: "BSL-1.0".to_string(), name: "Boost Software License 1.0".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "boost".to_string()] },
        SpdxEntry { id: "0BSD".to_string(), name: "BSD Zero Clause License".to_string(), category: "Permissive".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["permissive".to_string(), "unrestricted".to_string()] },
        SpdxEntry { id: "CC-BY-4.0".to_string(), name: "Creative Commons Attribution 4.0".to_string(), category: "Other".to_string(), osi: false, fsf: false, deprecated: false, keywords: vec!["creative-commons".to_string(), "attribution".to_string()] },
        SpdxEntry { id: "EPL-2.0".to_string(), name: "Eclipse Public License 2.0".to_string(), category: "Weak Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "eclipse".to_string()] },
        SpdxEntry { id: "OSL-3.0".to_string(), name: "Open Software License 3.0".to_string(), category: "Strong Copyleft".to_string(), osi: true, fsf: true, deprecated: false, keywords: vec!["copyleft".to_string(), "patent-termination".to_string()] },
    ]
}
