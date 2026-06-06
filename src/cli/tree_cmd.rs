use crate::core::LicenseDetector;
use crate::tree::TreeVisualizer;
use anyhow::{bail, Result};
use std::path::PathBuf;

pub async fn run(path: PathBuf, group_by_license: bool, format: String) -> Result<()> {
    if format != "tree" {
        println!("Generating dependency tree for: {}", path.display());
    }

    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    match format.as_str() {
        "tree" if group_by_license => TreeVisualizer::print_tree_grouped(&project),
        "tree" => TreeVisualizer::print_tree(&project),
        "grouped" => TreeVisualizer::print_tree_grouped(&project),
        "mermaid" => TreeVisualizer::print_tree_mermaid(&project),
        "dot" | "graphviz" => TreeVisualizer::print_tree_dot(&project),
        _ => bail!("Unknown format '{}'. Use: tree, grouped, mermaid, dot", format),
    }

    Ok(())
}
