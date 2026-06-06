use anyhow::Result;
use clap::CommandFactory;
use clap_complete::{generate_to, Shell};
use colored::Colorize;
use std::path::PathBuf;

pub fn run(output_dir: Option<PathBuf>) -> Result<()> {
    let dir = output_dir.unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    std::fs::create_dir_all(&dir)?;

    let shells = [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell];
    let names = ["bash", "zsh", "fish", "powershell"];

    let mut cmd = crate::cli::Cli::command();

    for (shell, name) in shells.iter().zip(names.iter()) {
        let path = generate_to(*shell, &mut cmd, "slicense", &dir)?;
        println!("  {} {} → {}", "✓".green(), name.bold(), path.display());
    }

    println!(
        "\n{} {}",
        "✓".green().bold(),
        format!("Completion scripts generated in {}", dir.display()).bold()
    );

    Ok(())
}
