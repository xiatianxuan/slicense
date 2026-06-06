use crate::core::CompatibilityChecker;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

#[derive(Serialize)]
struct CompatEntry {
    license: String,
    compatible: bool,
    note: String,
}

pub async fn run(license: String) -> Result<()> {
    let project_license = LicenseType::from_str(&license);

    let test_licenses = vec![
        ("MIT", LicenseType::Mit),
        ("Apache-2.0", LicenseType::Apache2),
        ("BSD-2-Clause", LicenseType::Bsd2),
        ("BSD-3-Clause", LicenseType::Bsd3),
        ("ISC", LicenseType::Isc),
        ("Zlib", LicenseType::Zlib),
        ("Unlicense", LicenseType::Unlicense),
        ("CC0-1.0", LicenseType::Cc0),
        ("0BSD", LicenseType::ZeroBsd),
        ("BSL-1.0", LicenseType::Bsl1),
        ("CC-BY-4.0", LicenseType::CcBy4),
        ("MPL-2.0", LicenseType::Mpl2),
        ("LGPL-2.1", LicenseType::Lgpl2),
        ("LGPL-3.0", LicenseType::Lgpl3),
        ("EPL-2.0", LicenseType::Epl2),
        ("OSL-3.0", LicenseType::Osl3),
        ("GPL-2.0", LicenseType::Gpl2),
        ("GPL-3.0", LicenseType::Gpl3),
        ("AGPL-3.0", LicenseType::Agpl3),
    ];

    let results: Vec<CompatEntry> = test_licenses.iter()
        .map(|(name, lic)| {
            let compatible = CompatibilityChecker::is_compatible_static(&project_license, lic);
            let note = if compatible {
                "✓ Compatible".to_string()
            } else {
                format!("✗ {} cannot use {}", project_license, lic)
            };
            CompatEntry {
                license: name.to_string(),
                compatible,
                note,
            }
        })
        .collect();

    if output::format() == output::OutputFormat::Json {
        output::json(&results);
        return Ok(());
    }

    println!("{}", format!("License compatibility with {}:", project_license).bold().cyan());
    println!();

    // 宽松许可证
    println!("{}", "Permissive:".bold());
    for entry in results.iter().filter(|e| {
        matches!(e.license.as_str(), "MIT" | "Apache-2.0" | "BSD-2-Clause" | "BSD-3-Clause" | "ISC" | "Zlib" | "Unlicense" | "CC0-1.0" | "0BSD" | "BSL-1.0" | "CC-BY-4.0")
    }) {
        print_compat(entry);
    }

    // 弱 copyleft
    println!("\n{}", "Weak copyleft:".bold());
    for entry in results.iter().filter(|e| {
        matches!(e.license.as_str(), "MPL-2.0" | "LGPL-2.1" | "LGPL-3.0" | "EPL-2.0" | "OSL-3.0")
    }) {
        print_compat(entry);
    }

    // 强 copyleft
    println!("\n{}", "Strong copyleft:".bold());
    for entry in results.iter().filter(|e| {
        matches!(e.license.as_str(), "GPL-2.0" | "GPL-3.0" | "AGPL-3.0")
    }) {
        print_compat(entry);
    }

    Ok(())
}

fn print_compat(entry: &CompatEntry) {
    if entry.compatible {
        println!("  {} {}", "✓".green(), entry.license);
    } else {
        println!("  {} {}", "✗".red(), entry.license);
    }
}
