use crate::ci::CiRunner;
use crate::cli::CiAction;
use anyhow::Result;
use colored::Colorize;

pub async fn run(action: CiAction) -> Result<()> {
    match action {
        CiAction::GitHub { path } => {
            println!("{}", "Generating GitHub Actions workflow...".cyan());
            CiRunner::generate_ci_template("github", &path)?;
            println!("\n{}", "✓ GitHub Actions workflow generated!".green().bold());
            println!("  File: {}", path.join(".github/workflows/license-check.yml").display());
        }
        CiAction::Gitlab { path } => {
            println!("{}", "Generating GitLab CI configuration...".cyan());
            CiRunner::generate_ci_template("gitlab", &path)?;
            println!("\n{}", "✓ GitLab CI configuration generated!".green().bold());
            println!("  File: {}", path.join(".gitlab-ci.yml").display());
        }
    }
    Ok(())
}
