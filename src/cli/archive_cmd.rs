use crate::output;
use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(
    path: PathBuf,
    output: Option<PathBuf>,
    include_source: bool,
) -> Result<()> {
    let output_path = output.unwrap_or_else(|| path.join("license-archive.zip"));
    let mut entries: Vec<ArchiveEntry> = Vec::new();

    // 1. 项目 LICENSE
    if let Some(lic_path) = find_license_file(&path) {
        entries.push(ArchiveEntry {
            name: "LICENSE".to_string(),
            path: lic_path,
        });
    }

    // 2. NOTICE / THIRD-PARTY
    for name in &["NOTICE", "THIRD-PARTY"] {
        let p = path.join(name);
        if p.exists() {
            entries.push(ArchiveEntry {
                name: name.to_string(),
                path: p,
            });
        }
    }

    // 3. 下载的依赖 LICENSE 文件
    let licenses_dir = path.join("licenses");
    if licenses_dir.is_dir() {
        if let Ok(iter) = std::fs::read_dir(&licenses_dir) {
            for entry in iter.flatten() {
                let p = entry.path();
                if p.is_file() {
                    entries.push(ArchiveEntry {
                        name: format!("licenses/{}", p.file_name().unwrap_or_default().to_string_lossy()),
                        path: p,
                    });
                }
            }
        }
    }

    // 4. 可选：源文件中的 SPDX 标识
    if include_source {
        // 统计有 SPDX 头的源文件但不实际包含
        let count = count_spdx_files(&path);
        if count > 0 {
            // 生成一个 index 文件
            let index_path = std::env::temp_dir().join("slicense-spdx-index.txt");
            let index_content = generate_spdx_index(&path)?;
            std::fs::write(&index_path, &index_content)?;
            entries.push(ArchiveEntry {
                name: "SPDX-files-index.txt".to_string(),
                path: index_path,
            });
        }
    }

    if entries.is_empty() {
        anyhow::bail!("No license files found to archive");
    }

    // 创建 zip
    let file = std::fs::File::create(&output_path)
        .context(format!("Failed to create {}", output_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for entry in &entries {
        zip.start_file(&entry.name, options.clone())
            .context(format!("Failed to add {} to archive", entry.name))?;
        let content = std::fs::read(&entry.path)
            .context(format!("Failed to read {}", entry.path.display()))?;
        std::io::Write::write_all(&mut zip, &content)
            .context(format!("Failed to write {} to archive", entry.name))?;
    }

    let archive = zip.finish().context("Failed to finalize archive")?;
    let metadata = archive.metadata().context("Failed to get archive metadata")?;

    let size = metadata.len();

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct Output {
            archive_path: String,
            total_files: usize,
            size_bytes: u64,
        }
        output::json(&Output {
            archive_path: output_path.display().to_string(),
            total_files: entries.len(),
            size_bytes: size,
        });
    } else {
        println!(
            "{} {}",
            "✓".green().bold(),
            format!("License archive created: {}", output_path.display()).bold()
        );
        println!("  Files: {} files", entries.len());
        println!("  Size:  {} KB", size / 1024);
    }

    Ok(())
}

struct ArchiveEntry {
    name: String,
    path: PathBuf,
}

fn find_license_file(path: &std::path::Path) -> Option<PathBuf> {
    let candidates = ["LICENSE", "LICENSE.txt", "LICENSE.md", "COPYING", "COPYRIGHT"];
    for name in &candidates {
        let candidate = path.join(name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn count_spdx_files(path: &std::path::Path) -> usize {
    let mut count = 0;
    let mut stack = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if !name.starts_with('.') && name != "node_modules" && name != "target" && name != "vendor" {
                        stack.push(p);
                    }
                } else if let Ok(content) = std::fs::read_to_string(&p) {
                    if content.contains("SPDX-License-Identifier") {
                        count += 1;
                    }
                }
            }
        }
    }

    count
}

fn generate_spdx_index(path: &std::path::Path) -> Result<String> {
    let mut index = String::from("# SPDX License Identifier Index\n\n");
    let mut found = Vec::new();
    let mut stack = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if !name.starts_with('.') && name != "node_modules" && name != "target" && name != "vendor" {
                        stack.push(p);
                    }
                } else if let Ok(content) = std::fs::read_to_string(&p) {
                    for line in content.lines() {
                        if line.contains("SPDX-License-Identifier") {
                            let rel = p.strip_prefix(path).unwrap_or(&p);
                            found.push(format!("- `{}`: {}", rel.display(), line.trim()));
                            break;
                        }
                    }
                }
            }
        }
    }

    for f in &found {
        index.push_str(&format!("{}\n", f));
    }

    Ok(index)
}
