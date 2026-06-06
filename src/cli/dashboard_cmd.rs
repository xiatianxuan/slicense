use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let total = project.dependencies.len();
    if total == 0 {
        println!("No dependencies found");
        return Ok(());
    }

    // 统计
    let mut permissive = 0usize;
    let mut copyleft = 0usize;
    let mut unknown = 0usize;
    let mut lic_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    for dep in &project.dependencies {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        *lic_counts.entry(lic.clone()).or_insert(0) += 1;
        if dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false) { copyleft += 1; }
        else if dep.license.is_some() { permissive += 1; }
        else { unknown += 1; }
    }

    let coverage = (permissive + copyleft) as f64 / total as f64 * 100.0;
    let risk = if copyleft > 0 { "MEDIUM" } else if unknown > 0 { "LOW" } else { "MINIMAL" };
    let risk_icon = match risk { "MEDIUM" => "🟡", "LOW" => "🟠", _ => "🟢" };

    // 计算简单分数
    let score = ((permissive as f64 / total as f64 * 70.0) + (coverage / 100.0 * 30.0)) as u32;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct DashOutput {
            project: String,
            score: u32,
            total_deps: usize,
            permissive: usize,
            copyleft: usize,
            unknown: usize,
            coverage: f64,
            risk: String,
            licenses: Vec<(String, usize)>,
        }
        output::json(&DashOutput {
            project: project.name.clone(),
            score,
            total_deps: total,
            permissive,
            copyleft,
            unknown,
            coverage,
            risk: risk.to_string(),
            licenses: lic_counts.into_iter().collect(),
        });
    } else {
        let w = 60;
        println!();
        println!("  {}", "═".repeat(w).dimmed());
        println!("  {}  {} — License Dashboard", "📊".bold(), project.name.bold());
        println!("  {}", "═".repeat(w).dimmed());
        println!();

        // 评分条
        let bar_filled = (score as usize * 30) / 100;
        let bar_empty = 30 - bar_filled;
        let bar_color = if score >= 90 { "█".green() } else if score >= 70 { "█".yellow() } else { "█".red() };
        println!("  Health:   [{:>30}]  {} / 100", format!("{}{}", bar_color.to_string().repeat(bar_filled), "░".dimmed().to_string().repeat(bar_empty)), score);
        println!();

        // 关键指标
        println!("  {}:", "Key Metrics".bold());
        println!("    Dependencies:    {:>5}  ({} direct, {} transitive)",
            total,
            project.dependencies.iter().filter(|d| d.is_direct).count(),
            project.dependencies.iter().filter(|d| !d.is_direct).count(),
        );
        println!("    Permissive:      {:>5}  ({:.0}%)", permissive, permissive as f64 / total as f64 * 100.0);
        println!("    Copyleft:        {:>5}  ({:.0}%)", copyleft, copyleft as f64 / total as f64 * 100.0);
        println!("    Unknown:         {:>5}  ({:.0}%)", unknown, unknown as f64 / total as f64 * 100.0);
        println!("    Coverage:        {:>5.1}%", coverage);
        println!("    Risk Level:      {} {}", risk_icon, risk);
        println!();

        // 许可证分布
        println!("  {}:", "License Distribution".bold());
        let max_count = lic_counts.values().max().unwrap_or(&1);
        for (lic, count) in &lic_counts {
            let bar_len = (*count as f64 / *max_count as f64 * 20.0) as usize;
            let lt = crate::models::LicenseType::from_str(lic);
            let bar_color = if lt.is_copyleft() { "▓".red() } else { "▓".green() };
            println!("    {:20} {:3} {}", lic.cyan(), count, bar_color.to_string().repeat(bar_len));
        }
        println!();
        println!("  {}", "═".repeat(w).dimmed());
    }

    Ok(())
}
