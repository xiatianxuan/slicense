use crate::package_manager;
use crate::tui::TuiApp;
use anyhow::Result;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let project = package_manager::parse_project(&path)?;
    let mut app = TuiApp::new(project);
    app.run()
}
