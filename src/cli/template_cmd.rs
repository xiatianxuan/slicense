use crate::core::generator::LicenseGenerator;
use crate::models::LicenseType;
use anyhow::{Context, Result};
use colored::Colorize;
use std::path::PathBuf;
use serde::Serialize;

use super::TemplateAction;

pub fn run(action: TemplateAction) -> Result<()> {
    match action {
        TemplateAction::List => run_list(),
        TemplateAction::Show { name } => run_show(&name),
        TemplateAction::Edit { name } => run_edit(&name),
        TemplateAction::Init { path } => run_init(path),
    }
}

fn run_list() -> Result<()> {
    let builtin_templates = get_builtin_templates();

    if crate::output::format() == crate::output::OutputFormat::Json {
        #[derive(Serialize)]
        struct TemplateInfo {
            id: String,
            name: String,
            builtin: bool,
            custom: bool,
        }
        let mut entries: Vec<TemplateInfo> = builtin_templates
            .iter()
            .map(|(id, name)| TemplateInfo {
                id: id.to_string(),
                name: name.to_string(),
                builtin: true,
                custom: false,
            })
            .collect();

        // Check custom templates
        if let Ok(custom_dir) = custom_template_dir() {
            if let Ok(entries_dir) = std::fs::read_dir(&custom_dir) {
                for entry in entries_dir.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.ends_with(".txt") || name.ends_with(".template") {
                            let id = name.trim_end_matches(".txt").trim_end_matches(".template").to_string();
                            if !entries.iter().any(|e| e.id == id) {
                                entries.push(TemplateInfo {
                                    id,
                                    name: name.to_string(),
                                    builtin: false,
                                    custom: true,
                                });
                            }
                        }
                    }
                }
            }
        }

        crate::output::json(&entries);
    } else {
        println!("{}", "┌─ Available License Templates ──────────".bold());
        println!("│ {}  {:<20}  {:<30}", "Type", "ID", "Full Name");
        println!("│ {}  {:<20}  {:<30}", "────", "────────────────────", "──────────────────────────────");
        for (id, name) in &builtin_templates {
            println!("│ {}  {:<20}  {:<30}", "builtin", id.cyan(), name);
        }

        // Check for custom templates
        if let Ok(custom_dir) = custom_template_dir() {
            if custom_dir.exists() {
                if let Ok(entries) = std::fs::read_dir(&custom_dir) {
                    for entry in entries.flatten() {
                        let file_name = entry.file_name().to_string_lossy().to_string();
                        if file_name.ends_with(".txt") || file_name.ends_with(".template") {
                            let id = file_name.trim_end_matches(".txt").trim_end_matches(".template").to_string();
                            // Skip if already shown as builtin
                            if !builtin_templates.iter().any(|(b, _)| b == &id) {
                                println!("│ {}  {:<20}  {:<30}", "custom", id.yellow(), file_name.dimmed());
                            }
                        }
                    }
                }
            }
        }

        println!(
            "│\n│ {} sl license template show <id>   — view template",
            "Use:".dimmed()
        );
        println!(
            "│     sl license template edit <id>   — edit (creates local copy)"
        );
        println!("{}", "└─────────────────────────────────────────".dimmed());
    }

    Ok(())
}

fn run_show(name: &str) -> Result<()> {
    let lt = LicenseType::from_str(name);
    let generator = LicenseGenerator::new();
    let content = generator.render(name, "{{author}}", Some("{{year}}"), Some("{{project}}"))
        .unwrap_or_else(|_| "Template not available".to_string());

    if crate::output::format() == crate::output::OutputFormat::Json {
        #[derive(Serialize)]
        struct TemplateOutput {
            id: String,
            name: String,
            content: String,
            is_custom: bool,
        }
        crate::output::json(&TemplateOutput {
            id: name.to_string(),
            name: lt.to_string(),
            content: content.clone(),
            is_custom: false,
        });
    } else {
        println!(
            "{} {}",
            "Template:".bold(),
            name.cyan().bold()
        );
        println!("{}", "─".repeat(60).dimmed());
        println!("{}", content);
        println!("{}", "─".repeat(60).dimmed());
        println!("{}", "Variables: {{author}}, {{year}}, {{project}}".dimmed());
    }

    Ok(())
}

fn run_edit(name: &str) -> Result<()> {
    // Template editing: save a copy to custom templates dir, then open in editor
    let custom_dir = custom_template_dir()?;
    std::fs::create_dir_all(&custom_dir)?;

    let template_path = custom_dir.join(format!("{}.txt", name));

    // Get built-in template content as starting point
    let generator = LicenseGenerator::new();
    let content = generator.render(name, "{{author}}", Some("{{year}}"), Some("{{project}}"))?;

    std::fs::write(&template_path, &content)
        .with_context(|| format!("Failed to write template to {}", template_path.display()))?;

    println!(
        "{} {}",
        "✓".green().bold(),
        format!("Created custom template: {}", template_path.display()).bold()
    );

    // Try to open in editor
    let editor = std::env::var("EDITOR")
        .or_else(|_| std::env::var("VISUAL"))
        .unwrap_or_else(|_| {
            if cfg!(windows) { "notepad".to_string() } else { "vi".to_string() }
        });

    println!("  Opening with editor: {}", editor.dimmed());
    let status = std::process::Command::new(&editor)
        .arg(&template_path)
        .status()
        .context("Failed to launch editor")?;

    if status.success() {
        println!("  {} Template saved: {}", "✓".green(), template_path.display());
    } else {
        eprintln!("  {} Editor exited with error", "✗".red());
    }

    Ok(())
}

fn run_init(path: PathBuf) -> Result<()> {
    // Initialize custom templates directory with example templates
    let templates_dir = path.join(".slicense-templates");
    std::fs::create_dir_all(&templates_dir)?;

    // Create a few example templates
    let examples = [
        ("MIT-custom.txt", "MIT License\n\nCopyright (c) {{year}} {{author}}\n\nCustom terms go here...\n"),
        ("Apache-2.0-custom.txt", "Apache License\nVersion 2.0\n\nCopyright {{year}} {{author}}\n\nCustom additions...\n"),
    ];

    for (filename, content) in &examples {
        let file_path = templates_dir.join(filename);
        if !file_path.exists() {
            std::fs::write(&file_path, content)?;
            println!("  {} Created {}", "✓".green(), file_path.display());
        } else {
            println!("  {} Skipped (exists): {}", "ℹ".dimmed(), file_path.display());
        }
    }

    println!(
        "\n{} {}",
        "✓".green().bold(),
        format!("Templates initialized in {}", templates_dir.display()).bold()
    );
    println!("  Use `slicense generate --template <path>` to use a custom template.");

    Ok(())
}

fn get_builtin_templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("MIT", "MIT License"),
        ("Apache-2.0", "Apache License 2.0"),
        ("BSD-2-Clause", "BSD 2-Clause License"),
        ("BSD-3-Clause", "BSD 3-Clause License"),
        ("GPL-2.0", "GNU General Public License v2.0"),
        ("GPL-3.0", "GNU General Public License v3.0"),
        ("LGPL-2.1", "GNU Lesser General Public License v2.1"),
        ("LGPL-3.0", "GNU Lesser General Public License v3.0"),
        ("AGPL-3.0", "GNU Affero General Public License v3.0"),
        ("MPL-2.0", "Mozilla Public License 2.0"),
        ("Unlicense", "The Unlicense"),
        ("ISC", "ISC License"),
        ("Zlib", "zlib/libpng License"),
        ("CC0-1.0", "Creative Commons Zero v1.0"),
        ("0BSD", "BSD Zero Clause License"),
        ("BSL-1.0", "Boost Software License 1.0"),
        ("CC-BY-4.0", "Creative Commons Attribution 4.0"),
        ("EPL-2.0", "Eclipse Public License 2.0"),
        ("OSL-3.0", "Open Software License 3.0"),
    ]
}

fn custom_template_dir() -> Result<PathBuf> {
    let config_dir = dirs::config_dir()
        .context("Cannot determine config directory")?;
    Ok(config_dir.join("slicense").join("templates"))
}
