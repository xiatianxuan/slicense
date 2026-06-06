use crate::core::LicenseDetector;
use crate::models::LicenseType;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    if project.dependencies.is_empty() {
        anyhow::bail!("No dependencies found — cannot suggest a license");
    }

    // 统计依赖许可证分布
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut copyleft_count = 0usize;
    let mut unknown_count = 0usize;

    for dep in &project.dependencies {
        let lic = dep
            .license
            .as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());
        *counts.entry(lic.clone()).or_insert(0) += 1;

        if dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false) {
            copyleft_count += 1;
        }
        if lic == "UNKNOWN" {
            unknown_count += 1;
        }
    }

    let total = project.dependencies.len();
    let mut sorted: Vec<_> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));
    let primary = &sorted[0].0;
    let primary_ratio = sorted[0].1 as f64 / total as f64;

    // 推荐逻辑
    let suggestion = suggest_license(primary, primary_ratio, copyleft_count, total, unknown_count);

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct SuggestOutput {
            recommended: String,
            confidence: String,
            reason: String,
            distribution: Vec<(String, usize)>,
            copyleft_count: usize,
            unknown_count: usize,
            suggestions: Vec<SuggestItem>,
        }
        #[derive(Serialize)]
        struct SuggestItem {
            license: String,
            score: f64,
            reason: String,
        }
        output::json(&SuggestOutput {
            recommended: suggestion.top_license.clone(),
            confidence: suggestion.confidence.clone(),
            reason: suggestion.top_reason.clone(),
            distribution: sorted.iter().map(|(l, c)| (l.clone(), *c)).collect(),
            copyleft_count,
            unknown_count,
            suggestions: suggestion
                .alternatives
                .iter()
                .map(|(l, s, r)| SuggestItem {
                    license: l.clone(),
                    score: *s,
                    reason: r.clone(),
                })
                .collect(),
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Suggestion", "💡".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();

        // 显示分布
        println!("  {}  ({} dependencies)", "Distribution:".bold(), total);
        for (lic, count) in &sorted {
            let pct = *count as f64 / total as f64 * 100.0;
            let bar_len = (pct / 5.0) as usize;
            let bar: String = "█".repeat(bar_len);
            let is_cp = LicenseType::from_str(lic).is_copyleft();
            let bar_color = if is_cp { bar.red() } else { bar.green() };
            println!(
                "    {:18} {:3} ({:5.1}%) {}",
                lic.cyan(),
                count,
                pct,
                bar_color,
            );
        }

        println!();
        println!("{}", "─".repeat(40).dimmed());
        println!();

        // 主推荐
        let conf_color = match suggestion.confidence.as_str() {
            "high" => "●".green(),
            "medium" => "●".yellow(),
            _ => "●".red(),
        };
        println!(
            "  {}  {} {} ({})",
            "Recommendation:".bold(),
            conf_color,
            suggestion.top_license.bold().green(),
            format!("{}% confidence", suggestion.top_confidence).dimmed()
        );
        println!("  {}", suggestion.top_reason.dimmed());

        // 替代方案
        if !suggestion.alternatives.is_empty() {
            println!();
            println!("  {}:", "Alternatives".bold());
            for (lic, score, reason) in &suggestion.alternatives {
                println!(
                    "    {:15}  score: {:.0}  {}",
                    lic.cyan(),
                    score * 100.0,
                    reason.dimmed(),
                );
            }
        }

        // 警告
        if copyleft_count > 0 {
            println!();
            println!(
                "  {}  {} copyleft dependency(ies) detected — your project license MUST be compatible",
                "⚠".yellow(),
                copyleft_count
            );
        }
        if unknown_count > 0 {
            println!(
                "  {}  {} unknown license(s) — resolve these first for a better recommendation",
                "⚠".yellow(),
                unknown_count
            );
        }
    }

    Ok(())
}

struct Suggestion {
    top_license: String,
    top_confidence: f64,
    top_reason: String,
    confidence: String,
    alternatives: Vec<(String, f64, String)>,
}

fn suggest_license(
    primary: &str,
    primary_ratio: f64,
    _copyleft_count: usize,
    _total: usize,
    _unknown_count: usize,
) -> Suggestion {
    let primary_lt = LicenseType::from_str(primary);
    let mut candidates: Vec<(String, f64, String)> = Vec::new();

    if primary_lt.is_copyleft() {
        // 主许可证是 copyleft → 你的项目也必须用 copyleft
        candidates.push((
            "GPL-3.0".to_string(),
            0.9,
            format!(
                "Most dependencies ({}) are {} — you need a copyleft project license",
                primary, primary_lt
            ),
        ));
        candidates.push((
            "Apache-2.0".to_string(),
            0.3,
            "Not recommended — may conflict with copyleft deps".to_string(),
        ));
    } else {
        // 主许可证是 permissive
        if primary == "MIT" || primary == "ISC" || primary == "BSD-3-Clause" || primary == "BSD-2-Clause" {
            candidates.push((
                "MIT".to_string(),
                0.95,
                format!("{}% of your dependencies are MIT/ISC/BSD — MIT is the natural choice", (primary_ratio * 100.0) as u32),
            ));
            candidates.push((
                "Apache-2.0".to_string(),
                0.85,
                "Adds patent protection — good for enterprise/commercial use".to_string(),
            ));
            candidates.push((
                "BSD-3-Clause".to_string(),
                0.75,
                "Permissive and widely compatible".to_string(),
            ));
        } else if primary == "Apache-2.0" {
            candidates.push((
                "Apache-2.0".to_string(),
                0.95,
                format!("{}% of dependencies are Apache-2.0 — match them", (primary_ratio * 100.0) as u32),
            ));
            candidates.push((
                "MIT".to_string(),
                0.85,
                "Simpler than Apache, widely adopted".to_string(),
            ));
        } else {
            candidates.push((
                "MIT".to_string(),
                0.80,
                "The most permissive and widely adopted license".to_string(),
            ));
            candidates.push((
                "Apache-2.0".to_string(),
                0.75,
                "Permissive with patent protection".to_string(),
            ));
        }
    }

    // 按分数排序
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let top = candidates.remove(0);

    let confidence = if top.1 >= 0.85 {
        "high"
    } else if top.1 >= 0.6 {
        "medium"
    } else {
        "low"
    };

    Suggestion {
        top_license: top.0,
        top_confidence: top.1,
        top_reason: top.2,
        confidence: confidence.to_string(),
        alternatives: candidates,
    }
}
