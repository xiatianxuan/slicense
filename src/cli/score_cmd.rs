use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    if project.dependencies.is_empty() {
        anyhow::bail!("No dependencies to score");
    }

    let total = project.dependencies.len();

    // 1. Permissive 占比 (40 分)
    let permissive_count = project.dependencies.iter().filter(|d| {
        d.license.as_ref().map(|l| l.is_permissive()).unwrap_or(false)
    }).count();
    let permissive_score = (permissive_count as f64 / total as f64 * 40.0) as u32;

    // 2. 许可证覆盖率 (30 分)
    let licensed = project.dependencies.iter().filter(|d| d.license.is_some()).count();
    let coverage_score = (licensed as f64 / total as f64 * 30.0) as u32;

    // 3. Copyleft 风险 (15 分，有 copyleft 扣分)
    let copyleft_count = project.dependencies.iter().filter(|d| {
        d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
    }).count();
    let copyleft_score = if copyleft_count == 0 {
        15u32
    } else if copyleft_count <= 2 {
        8
    } else if copyleft_count <= 5 {
        4
    } else {
        0
    };

    // 4. License 多样性 (10 分，越少越好管理)
    let unique_licenses: usize = {
        let mut set = std::collections::HashSet::new();
        for d in &project.dependencies {
            if let Some(ref l) = d.license {
                set.insert(l.to_string());
            }
        }
        set.len()
    };
    let diversity_score = match unique_licenses {
        1 => 10u32,
        2 => 9,
        3..=5 => 7,
        6..=8 => 5,
        _ => 2,
    };

    // 5. 高风险许可证 (5 分)
    let has_agpl = project.dependencies.iter().any(|d| {
        matches!(d.license.as_ref(), Some(crate::models::LicenseType::Agpl3))
    });
    let risk_score = if has_agpl { 0u32 } else { 5u32 };

    let total_score = permissive_score + coverage_score + copyleft_score + diversity_score + risk_score;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct ScoreOutput {
            score: u32,
            grade: String,
            permissive: u32,
            coverage: u32,
            copyleft: u32,
            diversity: u32,
            risk: u32,
            total_deps: usize,
            unique_licenses: usize,
            copyleft_count: usize,
        }
        output::json(&ScoreOutput {
            score: total_score,
            grade: get_grade(total_score).to_string(),
            permissive: permissive_score,
            coverage: coverage_score,
            copyleft: copyleft_score,
            diversity: diversity_score,
            risk: risk_score,
            total_deps: total,
            unique_licenses,
            copyleft_count,
        });
    } else {
        let grade = get_grade(total_score);
        let grade_color = match grade {
            "A+" | "A" | "A-" => format!("{}", grade.green().bold()),
            "B+" | "B" => format!("{}", grade.yellow().bold()),
            _ => format!("{}", grade.red().bold()),
        };

        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Health Score", "🏆".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  {}   {}  / 100", "Score:".bold(), format!("{:3}", total_score).green().bold());
        println!("  {}  {}", "Grade:".bold(), grade_color);
        println!();

        let bar = score_bar(total_score as usize, 30);
        println!("  {}", bar);
        println!();

        println!("  {}:", "Dimensions".bold());
        print_dimension("Permissive ratio", permissive_score, 40);
        print_dimension("License coverage", coverage_score, 30);
        print_dimension("Copyleft safety", copyleft_score, 15);
        print_dimension("License simplicity", diversity_score, 10);
        print_dimension("Risk (no AGPL)", risk_score, 5);

        println!();
        println!("  {}  {} deps, {} unique licenses, {} copyleft",
            "Summary:".dimmed(),
            total,
            unique_licenses,
            copyleft_count,
        );

        if copyleft_count > 0 {
            println!("  {}  {} copyleft dep(s) detected — review carefully", "⚠".yellow(), copyleft_count);
        }
    }

    Ok(())
}

fn get_grade(score: u32) -> &'static str {
    match score {
        97..=100 => "A+",
        93..=96 => "A",
        90..=92 => "A-",
        87..=89 => "B+",
        83..=86 => "B",
        80..=82 => "B-",
        77..=79 => "C+",
        73..=76 => "C",
        70..=72 => "C-",
        60..=69 => "D",
        _ => "F",
    }
}

fn score_bar(score: usize, width: usize) -> String {
    let filled = score * width / 100;
    let empty = width - filled;
    let color = if score >= 90 {
        "█".green()
    } else if score >= 70 {
        "█".yellow()
    } else {
        "█".red()
    };
    format!("  [{}{}]", color.to_string().repeat(filled), "░".dimmed().to_string().repeat(empty))
}

fn print_dimension(name: &str, score: u32, max: u32) {
    let pct = score as f64 / max as f64 * 100.0;
    let color = if pct >= 90.0 { "".to_string() } else if pct >= 70.0 { " (ok)".yellow().to_string() } else { " (low)".red().to_string() };
    println!("    {:25} {:2}/{:<2}  ({:.0}%){}", name, score, max, pct, color);
}
