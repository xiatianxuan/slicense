use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

pub fn run(license: Option<String>) -> Result<()> {
    if let Some(lic) = license {
        let lt = LicenseType::from_str(&lic);
        render_license_summary(&lt)?;
    } else {
        // 显示所有已知许可证的摘要
        let all = [
            LicenseType::Mit,
            LicenseType::Apache2,
            LicenseType::Bsd2,
            LicenseType::Bsd3,
            LicenseType::Gpl2,
            LicenseType::Gpl3,
            LicenseType::Lgpl2,
            LicenseType::Lgpl3,
            LicenseType::Agpl3,
            LicenseType::Mpl2,
            LicenseType::Unlicense,
            LicenseType::Isc,
            LicenseType::Zlib,
            LicenseType::Cc0,
            LicenseType::Bsl1,
            LicenseType::ZeroBsd,
            LicenseType::CcBy4,
            LicenseType::Epl2,
            LicenseType::Osl3,
        ];

        for lt in &all {
            let info = get_license_info(lt);
            if matches!(output::format(), output::OutputFormat::Json) {
                // 最后统一输出
            } else {
                let tag = if lt.is_copyleft() { "⛓".red() } else { "✓".green() };
                println!(
                    "  {}  {:15}  {}",
                    tag,
                    lt.to_string().cyan().bold(),
                    info.summary.dimmed()
                );
            }
        }

        if matches!(output::format(), output::OutputFormat::Json) {
            let entries: Vec<LicenseSummary> = all.iter().map(|lt| {
                let info = get_license_info(lt);
                LicenseSummary {
                    id: lt.to_string(),
                    name: info.name.to_string(),
                    category: if lt.is_copyleft() { "copyleft" } else { "permissive" }.to_string(),
                    summary: info.summary.to_string(),
                    allows: info.allows.iter().map(|s| s.to_string()).collect(),
                    requires: info.requires.iter().map(|s| s.to_string()).collect(),
                    forbids: info.forbids.iter().map(|s| s.to_string()).collect(),
                }
            }).collect();
            output::json(&entries);
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct LicenseSummary {
    id: String,
    name: String,
    category: String,
    summary: String,
    allows: Vec<String>,
    requires: Vec<String>,
    forbids: Vec<String>,
}

struct LicenseInfo {
    name: &'static str,
    summary: &'static str,
    allows: &'static [&'static str],
    requires: &'static [&'static str],
    forbids: &'static [&'static str],
}

fn get_license_info(lt: &LicenseType) -> LicenseInfo {
    match lt {
        LicenseType::Mit => LicenseInfo {
            name: "MIT License",
            summary: "A short, permissive license allowing nearly everything as long as the copyright notice is preserved",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable"],
        },
        LicenseType::Apache2 => LicenseInfo {
            name: "Apache License 2.0",
            summary: "A permissive license that also provides an express grant of patent rights",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing", "Patent use"],
            requires: &["Include copyright notice", "Include license notice", "State changes", "Include notice file"],
            forbids: &["Hold liable", "Use contributor's trademarks"],
        },
        LicenseType::Bsd2 => LicenseInfo {
            name: "BSD 2-Clause",
            summary: "A permissive license with minimal restrictions on redistribution",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable"],
        },
        LicenseType::Bsd3 => LicenseInfo {
            name: "BSD 3-Clause",
            summary: "A permissive license similar to BSD 2-Clause, but with a no-endorsement clause",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable", "Endorse using contributors' names"],
        },
        LicenseType::Gpl2 => LicenseInfo {
            name: "GNU General Public License v2.0",
            summary: "A strong copyleft license requiring derivative works to be distributed under the same license",
            allows: &["Commercial use", "Modification", "Distribution", "Private use"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source", "State changes", "Same license (copyleft)"],
            forbids: &["Hold liable", "Sublicense differently"],
        },
        LicenseType::Gpl3 => LicenseInfo {
            name: "GNU General Public License v3.0",
            summary: "A strong copyleft license with additional protections against patent retaliation and tivoization",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Patent protection"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source", "State changes", "Same license (copyleft)", "Install installation information"],
            forbids: &["Hold liable", "Sublicense differently", "Tivoization"],
        },
        LicenseType::Lgpl2 => LicenseInfo {
            name: "GNU Lesser General Public License v2.1",
            summary: "A weak copyleft license for libraries, allowing linking with non-copyleft code",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing (under certain conditions)"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source (for modified library)", "Same license for library modifications"],
            forbids: &["Hold liable"],
        },
        LicenseType::Lgpl3 => LicenseInfo {
            name: "GNU Lesser General Public License v3.0",
            summary: "Weak copyleft license for libraries, updated with GPLv3-style patent protection",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Patent protection"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source (for modified library)", "Same license for library modifications"],
            forbids: &["Hold liable", "Tivoization"],
        },
        LicenseType::Agpl3 => LicenseInfo {
            name: "GNU Affero General Public License v3.0",
            summary: "The strongest copyleft license — also covers users interacting over a network",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Patent protection", "Network use"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source", "State changes", "Same license (copyleft)", "Network is distribution"],
            forbids: &["Hold liable", "Tivoization", "Use without providing source to network users"],
        },
        LicenseType::Mpl2 => LicenseInfo {
            name: "Mozilla Public License 2.0",
            summary: "A weak copyleft license that requires modified files to be shared under MPL, but allows combining with other licenses",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing (for non-MPL parts)"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source (for modified MPL files)", "Same license (for MPL files)"],
            forbids: &["Hold liable", "Use contributor's trademarks"],
        },
        LicenseType::Unlicense => LicenseInfo {
            name: "The Unlicense",
            summary: "A public domain dedication — waives all copyright interest and dedicates the work to the public domain",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &[],
            forbids: &["Hold liable"],
        },
        LicenseType::Isc => LicenseInfo {
            name: "ISC License",
            summary: "A permissive license functionally equivalent to MIT, with slightly simplified language",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable"],
        },
        LicenseType::Zlib => LicenseInfo {
            name: "Zlib License",
            summary: "A very short permissive license used primarily for the zlib compression library",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable", "Misrepresent origin"],
        },
        LicenseType::Cc0 => LicenseInfo {
            name: "CC0 1.0 Universal",
            summary: "A public domain dedication — waives all copyright and related rights worldwide",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &[],
            forbids: &["Hold liable", "Assert copyright"],
        },
        LicenseType::Bsl1 => LicenseInfo {
            name: "Boost Software License 1.0",
            summary: "A permissive license allowing use with minimal restrictions, used by the Boost C++ libraries",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &["Include copyright notice", "Include license notice"],
            forbids: &["Hold liable"],
        },
        LicenseType::ZeroBsd => LicenseInfo {
            name: "BSD Zero Clause License",
            summary: "A maximally permissive license — even fewer restrictions than BSD 2-Clause, no attribution required",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Sublicensing"],
            requires: &[],
            forbids: &["Hold liable"],
        },
        LicenseType::CcBy4 => LicenseInfo {
            name: "Creative Commons Attribution 4.0",
            summary: "A license for creative works requiring attribution to the original author",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Adaptation"],
            requires: &["Give appropriate credit", "Provide link to license", "Indicate changes made"],
            forbids: &["Hold liable", "Use technological measures to restrict access"],
        },
        LicenseType::Epl2 => LicenseInfo {
            name: "Eclipse Public License 2.0",
            summary: "A weak copyleft license used by Eclipse Foundation projects, with patent retaliation clause",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Patent use"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source (for EPL files)", "Same license (for EPL files)"],
            forbids: &["Hold liable", "Sublicense differently (for EPL files)"],
        },
        LicenseType::Osl3 => LicenseInfo {
            name: "Open Software License 3.0",
            summary: "A copyleft license that also extends to patents and has a patent termination clause",
            allows: &["Commercial use", "Modification", "Distribution", "Private use", "Patent use"],
            requires: &["Include copyright notice", "Include license notice", "Disclose source", "Same license (copyleft)"],
            forbids: &["Hold liable", "Use contributor's trademarks"],
        },
        LicenseType::Custom(_s) => LicenseInfo {
            name: "Custom License",
            summary: "Custom license — review the terms manually",
            allows: &[],
            requires: &[],
            forbids: &[],
        },
    }
}

fn render_license_summary(lt: &LicenseType) -> Result<()> {
    let info = get_license_info(lt);

    if matches!(output::format(), output::OutputFormat::Json) {
        let entry = LicenseSummary {
            id: lt.to_string(),
            name: info.name.to_string(),
            category: if lt.is_copyleft() { "copyleft" } else { "permissive" }.to_string(),
            summary: info.summary.to_string(),
            allows: info.allows.iter().map(|s| s.to_string()).collect(),
            requires: info.requires.iter().map(|s| s.to_string()).collect(),
            forbids: info.forbids.iter().map(|s| s.to_string()).collect(),
        };
        output::json(&entry);
    } else {
        let category_color = if lt.is_copyleft() { "⛓ Copyleft".red() } else { "✓ Permissive".green() };
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  {}", lt.to_string().bold(), category_color);
        println!("  {}", info.name.dimmed());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  {}", info.summary);
        println!();

        if !info.allows.is_empty() {
            println!("  {}", "✅  Allows:".green());
            for a in info.allows {
                println!("    • {}", a);
            }
            println!();
        }

        if !info.requires.is_empty() {
            println!("  {}", "📋  Requires:".yellow());
            for r in info.requires {
                println!("    • {}", r);
            }
            println!();
        }

        if !info.forbids.is_empty() {
            println!("  {}", "🚫  Forbids:".red());
            for f in info.forbids {
                println!("    • {}", f);
            }
            println!();
        }

        if lt.is_copyleft() {
            println!("  {}  This is a {} license. Ensure your project is compatible.", "⚠".yellow(), 
                if matches!(lt, LicenseType::Agpl3) { "strong copyleft (AGPL)" } else { "copyleft" });
        }
    }

    Ok(())
}
