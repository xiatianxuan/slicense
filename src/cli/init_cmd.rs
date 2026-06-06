use crate::config::SlicenseConfig;
use crate::core::LicenseGenerator;
use anyhow::Result;
use chrono::Datelike;
use colored::Colorize;
use std::io::{self, Write};
use std::path::PathBuf;

/// 交互式初始化向导
pub async fn run(path: PathBuf) -> Result<()> {
    println!("{}", "=== slicense init ===".bold().green());
    println!("Interactive project license setup wizard\n");

    // 选择许可证类型
    let license_type = select_license()?;
    println!();

    // 输入作者名
    let author = prompt("Author name", "")?;
    if author.is_empty() {
        anyhow::bail!("Author name is required");
    }
    println!();

    // 输入项目名（可选）
    let project_name = prompt("Project name (optional)", "")?;
    println!();

    // 输入年份（可选，默认当前年份）
    let current_year = chrono::Utc::now().year().to_string();
    let year = prompt("Year", &current_year)?;
    println!();

    // 生成 LICENSE 文件
    let license_path = path.join("LICENSE");
    let generator = LicenseGenerator::new();
    let project = if project_name.is_empty() {
        None
    } else {
        Some(project_name.as_str())
    };
    generator.generate(
        &license_type,
        &author,
        Some(&year),
        project,
        &license_path,
    )?;
    println!("  ✓ {} {}", "Created".green().bold(), license_path.display());

    // 创建 .slicense.toml 配置
    let mut config = SlicenseConfig::default();
    config.default_license = Some(license_type.clone());
    config.default_author = Some(author.clone());
    config.save(&path)?;
    println!("  ✓ {} {}", "Created".green().bold(), path.join(".slicense.toml").display());

    // 输出 README 建议段落
    let readme_section = LicenseGenerator::generate_readme_section(&license_type);
    println!("\n{}", "Suggested README section:".bold());
    println!("{}", readme_section);

    // 提示全局配置
    println!("{}", "Tip: Run 'slicense config init' to create a global config file.".dimmed());
    println!("{}", "     Global config is stored at ~/.config/slicense/config.toml".dimmed());

    Ok(())
}

fn select_license() -> Result<String> {
    let licenses = vec![
        ("MIT", "MIT License (permissive)"),
        ("Apache-2.0", "Apache License 2.0 (permissive, patent grant)"),
        ("BSD-2-Clause", "BSD 2-Clause (permissive)"),
        ("BSD-3-Clause", "BSD 3-Clause (permissive)"),
        ("GPL-2.0", "GNU GPL v2 (copyleft)"),
        ("GPL-3.0", "GNU GPL v3 (copyleft)"),
        ("LGPL-2.1", "GNU LGPL v2.1 (weak copyleft)"),
        ("LGPL-3.0", "GNU LGPL v3 (weak copyleft)"),
        ("AGPL-3.0", "GNU AGPL v3 (network copyleft)"),
        ("MPL-2.0", "Mozilla Public License 2.0 (weak copyleft)"),
        ("EPL-2.0", "Eclipse Public License 2.0 (weak copyleft)"),
        ("CC-BY-4.0", "Creative Commons Attribution 4.0"),
        ("ISC", "ISC License (permissive)"),
        ("Unlicense", "The Unlicense (public domain)"),
    ];

    println!("{}", "Available licenses:".bold());
    for (i, (id, desc)) in licenses.iter().enumerate() {
        println!("  {:>2}. {} - {}", i + 1, id.cyan(), desc);
    }
    println!();

    let choice = prompt("Select license (number or SPDX ID)", "1")?;

    // 尝试解析为数字
    if let Ok(num) = choice.parse::<usize>() {
        if num >= 1 && num <= licenses.len() {
            return Ok(licenses[num - 1].0.to_string());
        } else {
            anyhow::bail!("Invalid selection '{}'. Choose a number between 1 and {}", num, licenses.len());
        }
    }

    // 直接使用输入的字符串
    Ok(choice)
}

fn prompt(label: &str, default: &str) -> Result<String> {
    if default.is_empty() {
        print!("{}: ", label.bold());
    } else {
        print!("{} [{}]: ", label.bold(), default.dimmed());
    }
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let input = input.trim().to_string();

    if input.is_empty() && !default.is_empty() {
        Ok(default.to_string())
    } else {
        Ok(input)
    }
}
