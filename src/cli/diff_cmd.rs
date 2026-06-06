use crate::audit::{LicenseAuditor, AuditReport};
use crate::core::LicenseDetector;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(
    path: PathBuf,
    from: Option<String>,
    to: Option<String>,
    git: bool,
) -> Result<()> {
    if git {
        run_git_diff(&path, &from.unwrap_or_else(|| "HEAD~1".to_string()), &to.unwrap_or_else(|| "HEAD".to_string())).await?;
        return Ok(());
    }

    let report = match (from, to) {
        (Some(from_file), Some(to_file)) => {
            // 比较两个快照文件
            LicenseAuditor::compare_snapshots(
                &PathBuf::from(&from_file),
                &PathBuf::from(&to_file),
            )?
        }
        (Some(from_file), None) => {
            // 与指定快照比较当前状态
            let mut detector = LicenseDetector::new()?;
            let project = detector.detect(&path).await?;
            LicenseAuditor::compare(&PathBuf::from(&from_file), &project)?
        }
        (None, _) => {
            // 默认：与 .slicense-snapshot.json 比较
            let snapshot_path = path.join(".slicense-snapshot.json");
            if !snapshot_path.exists() {
                anyhow::bail!(
                    "No snapshot found. Run 'slicense audit --save' first to create a snapshot."
                );
            }
            let mut detector = LicenseDetector::new()?;
            let project = detector.detect(&path).await?;
            LicenseAuditor::compare(&snapshot_path, &project)?
        }
    };

    print_diff_report(&report);

    if report.has_changes {
        std::process::exit(1);
    }

    Ok(())
}

async fn run_git_diff(project_path: &std::path::Path, from_rev: &str, to_rev: &str) -> Result<()> {
    // 切换到 from_rev，保存快照
    let temp_dir = std::env::temp_dir().join(format!("slicense-diff-{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir)?;

    let from_snapshot = temp_dir.join("from.json");
    let to_snapshot = temp_dir.join("to.json");

    // 在 from_rev 检测
    run_detect_at_revision(project_path, from_rev, &from_snapshot).await?;
    // 在 to_rev 检测
    run_detect_at_revision(project_path, to_rev, &to_snapshot).await?;

    let report = LicenseAuditor::compare_snapshots(&from_snapshot, &to_snapshot)?;

    let _ = std::fs::remove_dir_all(&temp_dir);

    println!(
        "{} {} → {}",
        "Diff:".bold(),
        from_rev.cyan(),
        to_rev.cyan()
    );
    print_diff_report(&report);

    if report.has_changes {
        std::process::exit(1);
    }

    Ok(())
}

async fn run_detect_at_revision(
    project_path: &std::path::Path,
    rev: &str,
    output: &std::path::Path,
) -> Result<()> {
    // 使用 git show 获取该 revision 的文件内容到临时目录
    let temp_work = std::env::temp_dir().join(format!("slicense-git-{}-{}", std::process::id(), rev.replace('/', "_")));
    std::fs::create_dir_all(&temp_work)?;

    // 获取项目标识文件列表
    let manifest_files = [
        "Cargo.toml", "Cargo.lock",
        "package.json", "package-lock.json",
        "go.mod", "go.sum",
        "requirements.txt", "pyproject.toml",
        "pom.xml", "build.gradle", "build.gradle.kts",
        "packages.config",
        "Gemfile", "Gemfile.lock",
        "pubspec.yaml", "pubspec.lock",
    ];

    let mut found = false;
    for file in &manifest_files {
        let output_path = temp_work.join(file);
        let git_path = format!("{}:{}", rev, file);
        let result = std::process::Command::new("git")
            .args(["show", &git_path])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .current_dir(project_path)
            .output();

        if let Ok(output) = result {
            if output.status.success() {
                // 确保父目录存在
                if let Some(parent) = output_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&output_path, &output.stdout)?;
                found = true;
            }
        }
    }

    if !found {
        anyhow::bail!("No manifest files found at revision '{}'", rev);
    }

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&temp_work).await?;
    crate::audit::LicenseAuditor::save_snapshot(&project, output)?;

    let _ = std::fs::remove_dir_all(&temp_work);

    Ok(())
}

fn print_diff_report(report: &AuditReport) {
    let format = output::format();
    if matches!(format, output::OutputFormat::Json) {
        #[derive(serde::Serialize)]
        struct DiffOutput {
            added: Vec<DiffEntry>,
            removed: Vec<DiffEntry>,
            changed: Vec<DiffEntry>,
            unchanged: usize,
        }
        #[derive(serde::Serialize)]
        struct DiffEntry {
            name: String,
            old_license: String,
            new_license: String,
            old_version: Option<String>,
            new_version: Option<String>,
        }
        let out = DiffOutput {
            added: report.added.iter().map(|e| DiffEntry {
                name: e.name.clone(),
                old_license: e.old_license.clone(),
                new_license: e.new_license.clone(),
                old_version: e.old_version.clone(),
                new_version: e.new_version.clone(),
            }).collect(),
            removed: report.removed.iter().map(|e| DiffEntry {
                name: e.name.clone(),
                old_license: e.old_license.clone(),
                new_license: e.new_license.clone(),
                old_version: e.old_version.clone(),
                new_version: e.new_version.clone(),
            }).collect(),
            changed: report.changed.iter().map(|e| DiffEntry {
                name: e.name.clone(),
                old_license: e.old_license.clone(),
                new_license: e.new_license.clone(),
                old_version: e.old_version.clone(),
                new_version: e.new_version.clone(),
            }).collect(),
            unchanged: report.unchanged.len(),
        };
        output::json(&out);
        return;
    }

    if !report.has_changes {
        println!("{}", "✓ No changes detected".green().bold());
        return;
    }

    if !report.added.is_empty() {
        println!("{}", "Added:".green().bold());
        for entry in &report.added {
            let ver = entry.new_version.as_deref().unwrap_or("?");
            println!("  + {} v{} [{}]", entry.name.green(), ver, entry.new_license);
        }
        println!();
    }

    if !report.removed.is_empty() {
        println!("{}", "Removed:".red().bold());
        for entry in &report.removed {
            let ver = entry.old_version.as_deref().unwrap_or("?");
            println!("  - {} v{} [{}]", entry.name.red(), ver, entry.old_license);
        }
        println!();
    }

    if !report.changed.is_empty() {
        println!("{}", "Changed:".yellow().bold());
        for entry in &report.changed {
            let old_ver = entry.old_version.as_deref().unwrap_or("?");
            let new_ver = entry.new_version.as_deref().unwrap_or("?");
            if entry.old_license != entry.new_license {
                println!(
                    "  ~ {} v{}→v{} [{} → {}]",
                    entry.name.yellow(),
                    old_ver, new_ver,
                    entry.old_license, entry.new_license
                );
            } else {
                println!(
                    "  ~ {} v{} → v{} [{}]",
                    entry.name.yellow(),
                    old_ver, new_ver,
                    entry.new_license
                );
            }
        }
        println!();
    }

    println!(
        "{}: {} added, {} removed, {} changed, {} unchanged",
        "Summary".bold(),
        report.added.len(),
        report.removed.len(),
        report.changed.len(),
        report.unchanged.len()
    );
}
