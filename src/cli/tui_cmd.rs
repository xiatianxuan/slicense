use crate::core::LicenseDetector;
use crate::tui::TuiApp;
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;
    let mut app = TuiApp::new(project);
    app.run()
}
