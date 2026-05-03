use crate::core::LicenseDetector;
use crate::tree::TreeVisualizer;
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    println!("Generating dependency tree for: {}", path.display());

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    TreeVisualizer::print_tree(&project);

    Ok(())
}
