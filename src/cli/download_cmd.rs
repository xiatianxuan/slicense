use crate::core::LicenseDetector;
use crate::package_manager;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

pub async fn run(
    path: PathBuf,
    output_dir: PathBuf,
    overwrite: bool,
) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let project_type = package_manager::detect_project_type(&path);

    // 创建输出目录
    let license_dir = if output_dir.is_absolute() {
        output_dir
    } else {
        path.join(&output_dir)
    };
    std::fs::create_dir_all(&license_dir)
        .context("Failed to create licenses output directory")?;

    let total = project.dependencies.len();
    let mut downloaded = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut results: Vec<DownloadResult> = Vec::new();

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("slicense/0.1.0")
        .build()
        .context("Failed to create HTTP client")?;
    let http = Arc::new(http);

    println!(
        "{} {}",
        "↓".bold(),
        format!("Downloading license files for {} dependencies...", total).bold()
    );
    println!("  Output: {}", license_dir.display());

    for dep in &project.dependencies {
        let out_file = license_dir.join(format!("{}-{}-LICENSE.txt", dep.name, dep.version));
        let out_file_alt = license_dir.join(format!("{}-LICENSE.txt", dep.name));

        if !overwrite && (out_file.exists() || out_file_alt.exists()) {
            skipped += 1;
            results.push(DownloadResult {
                name: dep.name.clone(),
                version: dep.version.clone(),
                status: "skipped".to_string(),
                path: if out_file.exists() { out_file } else { out_file_alt },
            });
            continue;
        }

        // 尝试多种策略获取 LICENSE 内容
        let content = fetch_license(&http, &dep.name, &dep.version, &dep.repository, &project_type).await;

        match content {
            Some(text) => {
                std::fs::write(&out_file, &text)
                    .with_context(|| format!("Failed to write {}", out_file.display()))?;
                downloaded += 1;
                results.push(DownloadResult {
                    name: dep.name.clone(),
                    version: dep.version.clone(),
                    status: "downloaded".to_string(),
                    path: out_file,
                });
                print!("  {} {} v{}", "✓".green(), dep.name, dep.version);
                println!("");
            }
            None => {
                failed += 1;
                results.push(DownloadResult {
                    name: dep.name.clone(),
                    version: dep.version.clone(),
                    status: "failed".to_string(),
                    path: PathBuf::new(),
                });
                print!("  {} {} v{}", "✗".red(), dep.name, dep.version);
                println!("  (no LICENSE URL available)");
            }
        }
    }

    // Summary
    println!();
    if crate::output::format() == crate::output::OutputFormat::Json {
        #[derive(Serialize)]
        struct DownloadSummary {
            total: usize,
            downloaded: usize,
            skipped: usize,
            failed: usize,
            output_directory: String,
            results: Vec<DownloadResult>,
        }
        crate::output::json(&DownloadSummary {
            total,
            downloaded,
            skipped,
            failed,
            output_directory: license_dir.display().to_string(),
            results,
        });
    } else {
        println!("{}", "═══ Download Summary ═══".bold());
        println!("  {} Total:     {}", "📦".dimmed(), total);
        println!("  {} Downloaded: {}", "✓".green(), downloaded);
        if skipped > 0 {
            println!("  {} Skipped:   {}", "ℹ".dimmed(), skipped);
        }
        if failed > 0 {
            println!("  {} Failed:    {}", "✗".red(), failed);
        }
        println!("  Output: {}", license_dir.display().to_string().dimmed());
    }

    Ok(())
}

#[derive(Debug, Serialize)]
struct DownloadResult {
    name: String,
    version: String,
    status: String,
    path: PathBuf,
}

async fn fetch_license(
    http: &reqwest::Client,
    name: &str,
    version: &str,
    repository: &Option<String>,
    project_type: &package_manager::ProjectType,
) -> Option<String> {
    // Strategy 1: 如果有 repository URL，尝试从中获取 LICENSE
    if let Some(repo_url) = repository {
        if let Ok(content) = try_fetch_from_repo(http, repo_url).await {
            if !content.is_empty() {
                return Some(content);
            }
        }
    }

    // Strategy 2: 如果是 Go 模块，用 proxy.golang.org
    if *project_type == package_manager::ProjectType::Go
        || name.contains("github.com/") || name.contains("golang.org/")
    {
        if let Ok(content) = fetch_go_license(http, name, version).await {
            if !content.is_empty() {
                return Some(content);
            }
        }
    }

    // Strategy 3: 尝试从 GitHub raw 推测 URL
    // 对于 npm 包：name 格式可能是 @scope/name 或 name
    // 尝试 raw.githubusercontent.com/<owner>/<name>/master/LICENSE
    if let Ok(content) = try_guess_github_raw(http, name).await {
        if !content.is_empty() {
            return Some(content);
        }
    }

    None
}

async fn try_fetch_from_repo(http: &reqwest::Client, repo_url: &str) -> Result<String> {
    // 尝试将 GitHub URL 转换为 raw.githubusercontent.com URL
    let raw_url = if repo_url.contains("github.com") {
        let parts: Vec<&str> = repo_url
            .trim_end_matches(".git")
            .split("github.com/")
            .collect();
        if parts.len() == 2 {
            format!("https://raw.githubusercontent.com/{}/main/LICENSE", parts[1])
        } else {
            return Err(anyhow::anyhow!("Cannot parse GitHub URL"));
        }
    } else if repo_url.contains("gitlab.com") {
        let parts: Vec<&str> = repo_url.split("gitlab.com/").collect();
        if parts.len() == 2 {
            format!("{}/-/raw/main/LICENSE", repo_url.trim_end_matches(".git"))
        } else {
            return Err(anyhow::anyhow!("Cannot parse GitLab URL"));
        }
    } else {
        return Err(anyhow::anyhow!("Unsupported repository host"));
    };

    // 尝试多个文件名
    for filename in &["LICENSE", "LICENSE.md", "LICENSE.txt", "License.txt", "license.txt", "LICENSE-MIT", "COPYING"] {
        let url = raw_url.trim_end_matches("LICENSE");
        let url = format!("{}{}", url, filename);
        match http.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(text) = resp.text().await {
                    if !text.is_empty() && text.len() < 500_000 {
                        return Ok(text);
                    }
                }
            }
            _ => continue,
        }
    }

    Err(anyhow::anyhow!("No LICENSE file found in repository"))
}

async fn fetch_go_license(http: &reqwest::Client, module: &str, version: &str) -> Result<String> {
    let encoded = module.replace('/', "%2F");
    let url = format!("https://proxy.golang.org/{}/{}/LICENSE", encoded, version);
    let resp = http.get(&url).send().await?;
    if resp.status().is_success() {
        let text = resp.text().await?;
        if !text.is_empty() {
            return Ok(text);
        }
    }
    Err(anyhow::anyhow!("Go proxy did not return LICENSE"))
}

async fn try_guess_github_raw(http: &reqwest::Client, name: &str) -> Result<String> {
    // 尝试 raw.githubusercontent.com 上的常见模式
    // npm 包名有时包含组织: @scope/name
    let clean_name = name.trim_start_matches('@');

    // 尝试常见的 owner/name 组合
    let candidates = vec![
        format!("https://raw.githubusercontent.com/{}/{}/main/LICENSE", clean_name, clean_name),
        format!("https://raw.githubusercontent.com/{}/{}/master/LICENSE", clean_name, clean_name),
        format!("https://raw.githubusercontent.com/npm/{}/main/LICENSE", clean_name),
    ];

    for url in &candidates {
        match http.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(text) = resp.text().await {
                    if !text.is_empty() && text.len() < 500_000 {
                        return Ok(text);
                    }
                }
            }
            _ => continue,
        }
    }

    Err(anyhow::anyhow!("Could not guess LICENSE URL for {}", name))
}
