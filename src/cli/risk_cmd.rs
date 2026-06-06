use crate::package_manager;
use crate::risk::RiskScorer;
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let project = package_manager::parse_project(&path)?;
    let report = RiskScorer::assess(&project);
    RiskScorer::print_report(&report);
    Ok(())
}
