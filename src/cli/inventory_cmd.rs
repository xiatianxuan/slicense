use crate::headers::HeaderScanner;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::path::PathBuf;

pub fn run(path: PathBuf, output_path: Option<PathBuf>, include_ok: bool) -> Result<()> {
    let mut entries = Vec::new();
    let mut total = 0usize;
    let mut with_header = 0usize;
    let mut missing = 0usize;

    for file in find_source_files(&path) {
        total += 1;
        let rel = file.strip_prefix(&path).unwrap_or(&file);
        let content = std::fs::read_to_string(&file).unwrap_or_default();

        let detected = detect_header_license(&content);
        let status = if detected.is_some() {
            with_header += 1;
            "has_header"
        } else if has_spdx_comment(&content) {
            with_header += 1;
            "has_spdx"
        } else {
            missing += 1;
            "missing"
        };

        if !include_ok && status != "missing" {
            continue;
        }

        entries.push(InventoryEntry {
            file: rel.display().to_string(),
            status: status.to_string(),
            detected_license: detected,
        });
    }

    if let Some(out) = output_path {
        let csv = generate_csv(&entries);
        std::fs::write(&out, csv)?;
    }

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct InvOutput {
            total_files: usize,
            with_header: usize,
            missing: usize,
            entries: Vec<InventoryEntry>,
        }
        output::json(&InvOutput {
            total_files: total,
            with_header,
            missing,
            entries,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  License Inventory", "📋".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        println!("  Total source files:  {}", total.to_string().cyan());
        println!("  With license header: {}", with_header.to_string().green());
        println!("  Missing header:      {}", missing.to_string().red());
        println!();

        let coverage = if total > 0 { with_header as f64 / total as f64 * 100.0 } else { 100.0 };
        println!("  Coverage: {:.1}%", coverage);

        if missing > 0 {
            println!();
            println!("  {}:", "Files missing license header".red().bold());
            for e in &entries {
                if e.status == "missing" {
                    println!("    • {}", e.file);
                }
            }
        }
    }

    if missing > 0 {
        std::process::exit(1);
    }
    Ok(())
}

#[derive(Serialize)]
struct InventoryEntry {
    file: String,
    status: String,
    detected_license: Option<String>,
}

fn find_source_files(path: &std::path::Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if !dir.is_dir() { continue; }
        let entries = match std::fs::read_dir(&dir) { Ok(e) => e, Err(_) => continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if !name.starts_with('.') && name != "node_modules" && name != "target" && name != "vendor" {
                    stack.push(p);
                }
            } else if HeaderScanner::is_source_file(&p) {
                files.push(p);
            }
        }
    }
    files
}

fn detect_header_license(content: &str) -> Option<String> {
    let first_lines: String = content.lines().take(5).collect::<Vec<_>>().join("\n");
    let scanner = crate::headers::HeaderScanner::new(crate::models::LicenseType::Mit);
    let _ = scanner;
    let upper = first_lines.to_uppercase();
    if upper.contains("MIT") { Some("MIT".to_string()) }
    else if upper.contains("APACHE") { Some("Apache-2.0".to_string()) }
    else if upper.contains("GPL") { Some("GPL".to_string()) }
    else if upper.contains("BSD") { Some("BSD".to_string()) }
    else if upper.contains("ISC") { Some("ISC".to_string()) }
    else if upper.contains("MPL") { Some("MPL-2.0".to_string()) }
    else { None }
}

fn has_spdx_comment(content: &str) -> bool {
    content.lines().take(10).any(|l| l.contains("SPDX-License-Identifier"))
}

fn generate_csv(entries: &[InventoryEntry]) -> String {
    let mut csv = "file,status,detected_license\n".to_string();
    for e in entries {
        csv.push_str(&format!("{},{},{}\n", e.file, e.status, e.detected_license.as_deref().unwrap_or("")));
    }
    csv
}
