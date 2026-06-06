use crate::models::{LicenseType, License, LicenseCompatibility};
use crate::output;
use anyhow::Result;
use colored::Colorize;

/// 获取已知许可证的详细信息
fn get_license_info(license_type: &LicenseType) -> License {
    let (name, url) = match license_type {
        LicenseType::Mit => ("MIT License", "https://opensource.org/licenses/MIT"),
        LicenseType::Apache2 => ("Apache License 2.0", "https://www.apache.org/licenses/LICENSE-2.0"),
        LicenseType::Bsd2 => ("BSD 2-Clause License", "https://opensource.org/licenses/BSD-2-Clause"),
        LicenseType::Bsd3 => ("BSD 3-Clause License", "https://opensource.org/licenses/BSD-3-Clause"),
        LicenseType::Gpl2 => ("GNU General Public License v2.0", "https://www.gnu.org/licenses/gpl-2.0"),
        LicenseType::Gpl3 => ("GNU General Public License v3.0", "https://www.gnu.org/licenses/gpl-3.0"),
        LicenseType::Lgpl2 => ("GNU Lesser General Public License v2.1", "https://www.gnu.org/licenses/lgpl-2.1"),
        LicenseType::Lgpl3 => ("GNU Lesser General Public License v3.0", "https://www.gnu.org/licenses/lgpl-3.0"),
        LicenseType::Agpl3 => ("GNU Affero General Public License v3.0", "https://www.gnu.org/licenses/agpl-3.0"),
        LicenseType::Mpl2 => ("Mozilla Public License 2.0", "https://www.mozilla.org/MPL/2.0/"),
        LicenseType::Unlicense => ("The Unlicense", "https://unlicense.org/"),
        LicenseType::Isc => ("ISC License", "https://opensource.org/licenses/ISC"),
        LicenseType::Zlib => ("zlib/libpng License", "https://opensource.org/licenses/Zlib"),
        LicenseType::Cc0 => ("Creative Commons Zero v1.0 Universal", "https://creativecommons.org/publicdomain/zero/1.0/"),
        LicenseType::Bsl1 => ("Boost Software License 1.0", "https://www.boost.org/LICENSE_1_0.txt"),
        LicenseType::ZeroBsd => ("BSD Zero Clause License", "https://opensource.org/licenses/0BSD"),
        LicenseType::CcBy4 => ("Creative Commons Attribution 4.0", "https://creativecommons.org/licenses/by/4.0/"),
        LicenseType::Epl2 => ("Eclipse Public License 2.0", "https://www.eclipse.org/legal/epl-2.0/"),
        LicenseType::Osl3 => ("Open Software License 3.0", "https://opensource.org/licenses/OSL-3.0"),
        LicenseType::Custom(s) => (s.as_str(), ""),
    };

    let template = match license_type {
        LicenseType::Mit => "宽松许可证，允许任意使用、修改、分发，需保留版权声明。",
        LicenseType::Apache2 => "宽松许可证，含专利授权条款。要求保留版权声明和变更记录。",
        LicenseType::Gpl3 => "强 Copyleft：衍生作品必须以 GPL-3.0 发布。含专利保护条款。",
        LicenseType::Agpl3 => "网络 Copyleft：SaaS/网络服务使用也触发开源义务。",
        LicenseType::Mpl2 => "弱 Copyleft：文件级别的 copyleft，允许与闭源代码组合。",
        _ => "——",
    };

    License {
        license_type: license_type.clone(),
        name: name.to_string(),
        template: template.to_string(),
        url: url.to_string(),
    }
}

pub async fn run(license_str: String, compare: Option<String>) -> Result<()> {
    let lt1 = LicenseType::from_str(&license_str);
    let info1 = get_license_info(&lt1);

    if let Some(second) = compare {
        let lt2 = LicenseType::from_str(&second);
        let info2 = get_license_info(&lt2);
        let compatible = lt1.is_permissive() || lt2.is_permissive();

        let reason = if lt1 == lt2 {
            Some("相同许可证".to_string())
        } else if lt1.is_permissive() && lt2.is_permissive() {
            Some("两者均为宽松许可证，互相兼容".to_string())
        } else if lt1.is_permissive() {
            Some(format!("{} 是宽松许可证，可被 {}", lt1, lt2))
        } else if lt2.is_permissive() {
            Some(format!("{} 是宽松许可证，可被 {}", lt2, lt1))
        } else {
            Some("两个 copyleft 许可证可能不兼容，请查阅具体条款".to_string())
        };

        let compat = LicenseCompatibility {
            license1: lt1.clone(),
            license2: lt2.clone(),
            compatible,
            reason,
        };

        if matches!(output::format(), output::OutputFormat::Json) {
            #[derive(serde::Serialize)]
            struct CompareOutput {
                license1: LicenseOutput,
                license2: LicenseOutput,
                compatible: bool,
                reason: Option<String>,
            }
            output::json(&CompareOutput {
                license1: LicenseOutput {
                    id: lt1.to_string(),
                    name: info1.name,
                    url: info1.url,
                    kind: if lt1.is_copyleft() { "copyleft" } else { "permissive" },
                },
                license2: LicenseOutput {
                    id: lt2.to_string(),
                    name: info2.name,
                    url: info2.url,
                    kind: if lt2.is_copyleft() { "copyleft" } else { "permissive" },
                },
                compatible: compat.compatible,
                reason: compat.reason,
            });
        } else {
            print_license_card(&info1, "1");
            println!();
            print_license_card(&info2, "2");
            println!();
            println!("{}", "─".repeat(50));
            if compat.compatible {
                println!(
                    "{} {}",
                    "✓ Compatible".green().bold(),
                    format!("— {}", compat.reason.as_deref().unwrap_or("")).dimmed()
                );
            } else {
                println!(
                    "{} {}",
                    "✗ Incompatible".red().bold(),
                    format!("— {}", compat.reason.as_deref().unwrap_or("")).dimmed()
                );
            }
        }
    } else {
        if matches!(output::format(), output::OutputFormat::Json) {
            #[derive(serde::Serialize)]
            struct LicenseOutput {
                id: String,
                name: String,
                url: String,
                kind: &'static str,
            }
            output::json(&LicenseOutput {
                id: lt1.to_string(),
                name: info1.name,
                url: info1.url,
                kind: if lt1.is_copyleft() { "copyleft" } else { "permissive" },
            });
        } else {
            print_license_card(&info1, "");
        }
    }

    Ok(())
}

fn print_license_card(info: &License, label: &str) {
    let kind = if info.license_type.is_copyleft() {
        "Copyleft".red()
    } else {
        "Permissive".green()
    };

    let header = if label.is_empty() {
        format!("{}", info.license_type.to_string())
    } else {
        format!("[{}] {}", label, info.license_type.to_string())
    };
    println!("{}", header.bold());
    println!("  {}", info.name);
    println!("  Type: {}", kind);
    if !info.url.is_empty() {
        println!("  URL:  {}", info.url.dimmed());
    }
    if !info.template.is_empty() && info.template != "——" {
        println!("  {}", info.template.dimmed());
    }
}

#[derive(serde::Serialize)]
struct LicenseOutput {
    id: String,
    name: String,
    url: String,
    kind: &'static str,
}
