use crate::models::{DependencyReport, LicenseReport, ProjectInfo, ReportSummary};
use anyhow::{Context, Result};
use chrono::Utc;
use colored::Colorize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct ReportGenerator;

impl ReportGenerator {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self
    }

    pub fn generate_report(project: &ProjectInfo) -> LicenseReport {
        let mut license_distribution: HashMap<String, usize> = HashMap::new();
        let mut copyleft_packages = Vec::new();
        let mut unknown_licenses = Vec::new();
        let mut direct_count = 0;
        let mut transitive_count = 0;

        for dep in &project.dependencies {
            if dep.is_direct {
                direct_count += 1;
            } else {
                transitive_count += 1;
            }

            let license_str = match &dep.license {
                Some(l) => {
                    if l.is_copyleft() {
                        copyleft_packages.push(dep.name.clone());
                    }
                    l.to_string()
                }
                None => {
                    unknown_licenses.push(dep.name.clone());
                    "UNKNOWN".to_string()
                }
            };

            *license_distribution.entry(license_str).or_insert(0) += 1;
        }

        let dependencies = project
            .dependencies
            .iter()
            .map(|dep| DependencyReport {
                name: dep.name.clone(),
                version: dep.version.clone(),
                license: dep.license.clone(),
                license_text: None,
                repository: dep.repository.clone(),
                is_direct: dep.is_direct,
            })
            .collect();

        LicenseReport {
            project_name: project.name.clone(),
            project_version: project.version.clone(),
            project_license: project.license.clone(),
            generated_at: Utc::now().to_rfc3339(),
            dependencies,
            summary: ReportSummary {
                total_dependencies: project.dependencies.len(),
                direct_dependencies: direct_count,
                transitive_dependencies: transitive_count,
                license_distribution,
                has_copyleft: !copyleft_packages.is_empty(),
                copyleft_packages,
                unknown_licenses,
            },
        }
    }

    pub fn export_markdown(report: &LicenseReport, output: Option<&Path>) -> Result<String> {
        let mut md = String::new();

        md.push_str(&format!("# License Report: {}\n\n", report.project_name));
        md.push_str(&format!("**Version:** {}\n", report.project_version));
        md.push_str(&format!(
            "**License:** {}\n",
            report
                .project_license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "Not specified".to_string())
        ));
        md.push_str(&format!("**Generated:** {}\n\n", report.generated_at));

        md.push_str("## Summary\n\n");
        md.push_str(&format!(
            "- **Total dependencies:** {}\n",
            report.summary.total_dependencies
        ));
        md.push_str(&format!(
            "- **Direct dependencies:** {}\n",
            report.summary.direct_dependencies
        ));
        md.push_str(&format!(
            "- **Transitive dependencies:** {}\n",
            report.summary.transitive_dependencies
        ));

        if report.summary.has_copyleft {
            md.push_str(&format!(
                "\n⚠️ **Copyleft licenses detected:** {}\n",
                report.summary.copyleft_packages.join(", ")
            ));
        }

        if !report.summary.unknown_licenses.is_empty() {
            md.push_str(&format!(
                "\n❓ **Unknown licenses:** {}\n",
                report.summary.unknown_licenses.join(", ")
            ));
        }

        md.push_str("\n## License Distribution\n\n");
        md.push_str("| License | Count |\n");
        md.push_str("|---------|-------|\n");
        let mut sorted_licenses: Vec<_> = report.summary.license_distribution.iter().collect();
        sorted_licenses.sort_by(|a, b| b.1.cmp(a.1));
        for (license, count) in sorted_licenses {
            md.push_str(&format!("| {} | {} |\n", license, count));
        }

        md.push_str("\n## Dependencies\n\n");
        md.push_str("| Name | Version | License | Direct |\n");
        md.push_str("|------|---------|---------|--------|\n");
        for dep in &report.dependencies {
            let license_str = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            let direct_str = if dep.is_direct { "✓" } else { "" };
            md.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                dep.name, dep.version, license_str, direct_str
            ));
        }

        if let Some(output_path) = output {
            fs::write(output_path, &md)
                .context(format!("Failed to write report to {:?}", output_path))?;
        }

        Ok(md)
    }

    pub fn export_json(report: &LicenseReport, output: Option<&Path>) -> Result<String> {
        let json = serde_json::to_string_pretty(report)?;

        if let Some(output_path) = output {
            fs::write(output_path, &json)
                .context(format!("Failed to write report to {:?}", output_path))?;
        }

        Ok(json)
    }

    pub fn export_csv(report: &LicenseReport, output: Option<&Path>) -> Result<String> {
        let mut csv = String::new();
        csv.push_str("name,version,license,direct,repository\n");

        for dep in &report.dependencies {
            let license_str = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            let repo = dep.repository.as_deref().unwrap_or("");
            csv.push_str(&format!(
                "{},{},{},{},{}\n",
                Self::csv_escape(&dep.name),
                Self::csv_escape(&dep.version),
                Self::csv_escape(&license_str),
                dep.is_direct,
                Self::csv_escape(repo)
            ));
        }

        if let Some(output_path) = output {
            fs::write(output_path, &csv)
                .context(format!("Failed to write report to {:?}", output_path))?;
        }

        Ok(csv)
    }

    fn csv_escape(s: &str) -> String {
        if s.contains(',') || s.contains('"') || s.contains('\n') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }

    fn html_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#x27;")
    }

    pub fn export_html(report: &LicenseReport, output: Option<&Path>) -> Result<String> {
        let project_name = Self::html_escape(&report.project_name);
        let project_version = Self::html_escape(&report.project_version);
        let project_license = Self::html_escape(
            &report.project_license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "Not specified".to_string())
        );

        let license_dist_rows: String = report.summary.license_distribution.iter()
            .map(|(l, c)| format!("<tr><td>{}</td><td>{}</td></tr>", Self::html_escape(l), c))
            .collect::<Vec<_>>()
            .join("\n        ");

        let dep_rows: String = report.dependencies.iter()
            .map(|d| {
                let license_str = Self::html_escape(
                    &d.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string())
                );
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    Self::html_escape(&d.name),
                    Self::html_escape(&d.version),
                    license_str,
                    if d.is_direct { "✓" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n        ");

        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>License Report: {}</title>
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; max-width: 1200px; margin: 0 auto; padding: 20px; }}
        h1, h2 {{ color: #333; }}
        table {{ border-collapse: collapse; width: 100%; margin: 20px 0; }}
        th, td {{ border: 1px solid #ddd; padding: 8px; text-align: left; }}
        th {{ background-color: #f5f5f5; }}
        tr:nth-child(even) {{ background-color: #f9f9f9; }}
        .warning {{ color: #e65100; font-weight: bold; }}
        .error {{ color: #c62828; font-weight: bold; }}
        .summary {{ background: #e3f2fd; padding: 15px; border-radius: 5px; margin: 20px 0; }}
    </style>
</head>
<body>
    <h1>License Report: {}</h1>
    <p><strong>Version:</strong> {}</p>
    <p><strong>License:</strong> {}</p>
    <p><strong>Generated:</strong> {}</p>

    <div class="summary">
        <h2>Summary</h2>
        <ul>
            <li><strong>Total dependencies:</strong> {}</li>
            <li><strong>Direct dependencies:</strong> {}</li>
            <li><strong>Transitive dependencies:</strong> {}</li>
        </ul>
    </div>

    <h2>License Distribution</h2>
    <table>
        <tr><th>License</th><th>Count</th></tr>
        {}
    </table>

    <h2>Dependencies</h2>
    <table>
        <tr><th>Name</th><th>Version</th><th>License</th><th>Direct</th></tr>
        {}
    </table>
</body>
</html>"#,
            project_name,
            project_name,
            project_version,
            project_license,
            report.generated_at,
            report.summary.total_dependencies,
            report.summary.direct_dependencies,
            report.summary.transitive_dependencies,
            license_dist_rows,
            dep_rows
        );

        if let Some(output_path) = output {
            fs::write(output_path, &html)
                .context(format!("Failed to write report to {:?}", output_path))?;
        }

        Ok(html)
    }

    pub fn print_report(report: &LicenseReport) {
        println!("\n{}", "=== License Report ===".bold().green());
        println!("Project: {} v{}", report.project_name.bold(), report.project_version);
        println!(
            "License: {}",
            report.project_license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "Not specified".to_string()).cyan()
        );

        println!("\n{}", "Summary:".bold());
        println!("  Total: {}", report.summary.total_dependencies);
        println!("  Direct: {}", report.summary.direct_dependencies);
        println!("  Transitive: {}", report.summary.transitive_dependencies);

        if report.summary.has_copyleft {
            println!(
                "\n  {} Copyleft packages: {}",
                "⚠".yellow(),
                report.summary.copyleft_packages.join(", ").yellow()
            );
        }

        if !report.summary.unknown_licenses.is_empty() {
            println!(
                "\n  {} Unknown licenses: {}",
                "❓".yellow(),
                report.summary.unknown_licenses.join(", ").yellow()
            );
        }

        println!("\n{}", "License Distribution:".bold());
        let mut sorted: Vec<_> = report.summary.license_distribution.iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (license, count) in sorted {
            println!("  {}: {}", license, count);
        }
    }
}
