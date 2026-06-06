use crate::core::LicenseDetector;
use anyhow::{Context, Result};
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, output_dir: Option<PathBuf>, author: Option<String>) -> Result<()> {
    let out = output_dir.unwrap_or_else(|| path.clone());
    std::fs::create_dir_all(&out)?;

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;
    let project_license = project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "MIT".to_string());
    let author_name = author.unwrap_or_else(|| "Project Authors".to_string());

    // 1. README license section
    let readme_section = format!(
        "## License\n\nThis project is licensed under the {} License.\n\nSee the [LICENSE](LICENSE) file for the full license text.\n\n### Third-Party Licenses\n\nThis project includes third-party software under the following licenses:\n\n",
        project_license
    );

    // 2. CONTRIBUTING CLA section
    let contributing = format!(
        "# Contributing\n\n## License Agreement\n\nBy contributing to this project, you agree that your contributions will be licensed under the **{} License**.\n\n## How to Contribute\n\n1. Fork the repository\n2. Create a feature branch\n3. Make your changes\n4. Submit a pull request\n\nAll contributions must include appropriate license headers in source files.\n",
        project_license
    );

    // 3. NOTICE file
    let mut notice = format!(
        "NOTICE — {}\n{}\n\nThis product includes software developed by {}.\n\n",
        project.name,
        "=".repeat(40),
        author_name
    );
    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "Unknown".to_string());
        notice.push_str(&format!("- {} v{} ({})\n", dep.name, dep.version, lic));
    }

    // 4. THIRD-PARTY file
    let mut third_party = String::new();
    third_party.push_str(&format!("THIRD-PARTY SOFTWARE — {}\n{}\n\n", project.name, "=".repeat(40)));
    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "Unknown".to_string());
        third_party.push_str(&format!("\n## {} v{}\n\nLicense: {}\n", dep.name, dep.version, lic));
        if let Some(ref desc) = dep.description {
            third_party.push_str(&format!("{}\n", desc));
        }
    }

    // 写入文件
    let files = [
        ("LICENSE-README-SECTION.md", &readme_section),
        ("CONTRIBUTING.md", &contributing),
        ("NOTICE", &notice),
        ("THIRD-PARTY.txt", &third_party),
    ];

    for (name, content) in &files {
        let p = out.join(name);
        std::fs::write(&p, content).context(format!("Failed to write {}", p.display()))?;
    }

    println!("{}", "════════════════════════════════════".bold());
    println!("  {}  Legal Documents Generated", "⚖️".bold());
    println!("{}", "════════════════════════════════════".bold());
    println!();
    for (name, _) in &files {
        println!("  {} → {}", "✓".green().bold(), out.join(name).display());
    }
    println!();
    println!("  {} {} deps covered under {}", "Summary:".dimmed(), project.dependencies.len(), project_license.cyan());

    Ok(())
}
