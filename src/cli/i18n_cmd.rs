use crate::cli::I18nAction;
use crate::output;
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

pub fn run(action: I18nAction) -> Result<()> {
    match action {
        I18nAction::List => run_list(),
        I18nAction::Show => {
            show_current();
            Ok(())
        }
        I18nAction::Set { lang } => {
            crate::i18n::init(&lang);
            run_list()
        }
    }
}

fn show_current() {
    let current = std::env::var("SLICENSE_LANG").unwrap_or_else(|_| "en".to_string());
    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct Current { lang: String }
        output::json(&Current { lang: current });
    } else {
        println!("  {} Current language: {}", "🌐".bold(), current.cyan().bold());
        let msg = "Set SLICENSE_LANG=zh to switch to Chinese".dimmed();
        println!("  {}", msg);
    }
}

fn run_list() -> Result<()> {
    let current = "en"; // 默认英文
    let available = vec![
        ("en", "English", true),
        ("zh", "中文 (Chinese)", false),
    ];

    if matches!(output::format(), output::OutputFormat::Json) {
        #[derive(Serialize)]
        struct I18nOutput {
            current: String,
            available: Vec<LangEntry>,
        }
        #[derive(Serialize)]
        struct LangEntry {
            code: String,
            name: String,
            is_default: bool,
        }
        let entries: Vec<LangEntry> = available.iter().map(|(c, n, d)| LangEntry {
            code: c.to_string(),
            name: n.to_string(),
            is_default: *d,
        }).collect();
        output::json(&I18nOutput {
            current: current.to_string(),
            available: entries,
        });
    } else {
        println!("{}", "════════════════════════════════════".bold());
        println!("  {}  Language / 语言  (i18n)", "🌐".bold());
        println!("{}", "════════════════════════════════════".bold());
        println!();
        for (code, name, is_default) in &available {
            let marker = if *is_default { "← default".dimmed() } else { "".dimmed() };
            println!(
                "  {}  {:<10}  {} {}",
                "·".green(),
                code.to_uppercase().bold(),
                name,
                marker,
            );
        }
        println!();
        println!("  {}", "To switch: slicense i18n set zh".dimmed());
        println!("  {}", "Supported: English (en), Chinese (zh)".dimmed());
    }

    Ok(())
}
