use crate::config::SlicenseConfig;
use crate::headers::HeaderScanner;
use crate::models::LicenseType;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, license: Option<String>) -> Result<()> {
    // 确定期望的许可证类型
    let expected_license = if let Some(lic) = license {
        LicenseType::from_str(&lic)
    } else {
        // 从配置或项目中获取
        let config = SlicenseConfig::load(&path)?;
        if let Some(lic) = config.default_license {
            LicenseType::from_str(&lic)
        } else {
            // 尝试从 Cargo.toml 获取
            let cargo_toml = path.join("Cargo.toml");
            if cargo_toml.exists() {
                let content = std::fs::read_to_string(&cargo_toml)?;
                if let Ok(toml) = content.parse::<toml::Value>() {
                    if let Some(license) = toml.get("package").and_then(|p| p.get("license")).and_then(|l| l.as_str()) {
                        LicenseType::from_str(license)
                    } else {
                        anyhow::bail!("No license specified. Use --license flag or set default_license in .slicense.toml");
                    }
                } else {
                    anyhow::bail!("No license specified. Use --license flag or set default_license in .slicense.toml");
                }
            } else {
                anyhow::bail!("No license specified. Use --license flag or set default_license in .slicense.toml");
            }
        }
    };

    println!("{}", "Scanning source file headers...".cyan());
    println!("Expected license: {}\n", expected_license);

    let scanner = HeaderScanner::new(expected_license);
    let report = scanner.scan(&path)?;

    HeaderScanner::print_report(&report);

    // 返回非零退出码如果有问题
    if report.files_missing_header > 0 || report.files_with_wrong_header > 0 {
        std::process::exit(1);
    }

    Ok(())
}
