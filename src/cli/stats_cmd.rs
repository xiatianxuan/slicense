use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;
use std::collections::HashMap;

pub async fn run(path: PathBuf, _samples: usize) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    // Git 历史分析
    let git_stats = analyze_git_history(&path)?;

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct StatsOutput {
            project_name: String,
            project_version: String,
            project_license: Option<String>,
            total_deps: usize,
            direct_deps: usize,
            transitive_deps: usize,
            license_distribution: HashMap<String, usize>,
            copyleft_count: usize,
            copyleft_ratio: f64,
            git_commits: usize,
            git_first_commit: String,
            git_last_commit: String,
            dep_file_changes: usize,
        }
        let mut dist = HashMap::new();
        for dep in &project.dependencies {
            let lic = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            *dist.entry(lic).or_default() += 1;
        }
        let copyleft = project.dependencies.iter().filter(|d| {
            d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
        }).count();
        let copyleft_ratio = if project.dependencies.is_empty() {
            0.0
        } else {
            copyleft as f64 / project.dependencies.len() as f64
        };

        output::json(&StatsOutput {
            project_name: project.name.clone(),
            project_version: project.version.clone(),
            project_license: project.license.as_ref().map(|l| l.to_string()),
            total_deps: project.dependencies.len(),
            direct_deps: project.dependencies.iter().filter(|d| d.is_direct).count(),
            transitive_deps: project.dependencies.iter().filter(|d| !d.is_direct).count(),
            license_distribution: dist,
            copyleft_count: copyleft,
            copyleft_ratio,
            git_commits: git_stats.total_commits,
            git_first_commit: git_stats.first_commit.clone(),
            git_last_commit: git_stats.last_commit.clone(),
            dep_file_changes: git_stats.dep_file_commits,
        });
        return Ok(());
    }

    // === Human 输出 ===

    println!("{}", "═══════════════════════════════════".bold());
    println!(
        "  {}  {} v{}",
        "Stats for".bold(),
        project.name.bold(),
        project.version
    );
    println!("{}", "═══════════════════════════════════".bold());

    // 项目基本信息
    println!();
    println!("{}", "┌─ Project ─────────────────────────".bold());
    println!(
        "│ License: {}",
        project.license.as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "N/A".to_string())
            .cyan()
    );
    println!("{}", "└──────────────────────────────────".dimmed());

    // 依赖统计
    println!();
    println!("{}", "┌─ Dependencies ────────────────────".bold());
    println!("│ Total:      {}", project.dependencies.len().to_string().bold());
    println!(
        "│ Direct:     {}",
        project.dependencies.iter().filter(|d| d.is_direct).count()
    );
    println!(
        "│ Transitive: {}",
        project.dependencies.iter().filter(|d| !d.is_direct).count()
    );

    let copyleft = project.dependencies.iter().filter(|d| {
        d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
    }).count();
    let copyleft_pct = if project.dependencies.is_empty() {
        0.0
    } else {
        copyleft as f64 / project.dependencies.len() as f64 * 100.0
    };
    println!("│ Copyleft:   {} ({:.1}%)", copyleft, copyleft_pct);
    println!("{}", "└──────────────────────────────────".dimmed());

    // 许可证分布
    println!();
    println!("{}", "┌─ License Distribution ────────────".bold());
    let mut dist: HashMap<String, usize> = HashMap::new();
    for dep in &project.dependencies {
        let lic = dep.license.as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());
        *dist.entry(lic).or_default() += 1;
    }
    let mut sorted: Vec<_> = dist.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));
    for (lic, count) in &sorted {
        let bar = "█".repeat((**count).min(40));
        println!("│ {:14} {:>3}  {}", lic, count, bar.dimmed());
    }
    println!("{}", "└──────────────────────────────────".dimmed());

    // Git 历史
    println!();
    println!("{}", "┌─ Git History ─────────────────────".bold());
    println!("│ Commits:      {}", git_stats.total_commits);
    println!("│ First commit: {}", git_stats.first_commit.dimmed());
    println!("│ Last commit:  {}", git_stats.last_commit.dimmed());
    println!(
        "│ Dep changes:  {} (commits touching dependency files)",
        git_stats.dep_file_commits
    );
    println!("{}", "└──────────────────────────────────".dimmed());

    Ok(())
}

struct GitStats {
    total_commits: usize,
    first_commit: String,
    last_commit: String,
    dep_file_commits: usize,
}

fn analyze_git_history(path: &std::path::Path) -> Result<GitStats> {
    // 检查是否是 git 仓库
    let git_dir = path.join(".git");
    if !git_dir.exists() {
        return Ok(GitStats {
            total_commits: 0,
            first_commit: "N/A (not a git repo)".to_string(),
            last_commit: "N/A (not a git repo)".to_string(),
            dep_file_commits: 0,
        });
    }

    // 总提交数
    let total = run_git(path, &["rev-list", "--count", "HEAD"])?;
    let total_commits: usize = total.trim().parse().unwrap_or(0);

    // 首次提交日期
    let first = run_git(path, &["log", "--reverse", "--pretty=format:%ai", "--max-count=1"])?;
    let first_commit = first.trim().to_string();

    // 最后提交日期
    let last = run_git(path, &["log", "--pretty=format:%ai", "--max-count=1"])?;
    let last_commit = last.trim().to_string();

    // 依赖文件变更次数
    let dep_files = [
        "Cargo.toml", "Cargo.lock",
        "package.json", "package-lock.json",
        "go.mod", "go.sum",
        "requirements.txt", "pyproject.toml",
        "pom.xml", "build.gradle",
        "Gemfile",
        "pubspec.yaml",
    ];
    let mut dep_file_commits = 0usize;
    for file in &dep_files {
        let count = run_git(path, &["rev-list", "--count", "HEAD", "--", file])?;
        dep_file_commits += count.trim().parse::<usize>().unwrap_or(0);
    }

    Ok(GitStats {
        total_commits,
        first_commit,
        last_commit,
        dep_file_commits,
    })
}

fn run_git(path: &std::path::Path, args: &[&str]) -> Result<String> {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(path)
        .output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Ok(String::new())
    }
}
