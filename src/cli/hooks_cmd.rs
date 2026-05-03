use crate::hooks::HooksManager;
use crate::cli::HooksAction;
use anyhow::Result;

pub async fn run(action: HooksAction) -> Result<()> {
    match action {
        HooksAction::Install { path } => {
            let hooks = HooksManager::new(path);
            hooks.install()
        }
        HooksAction::Uninstall { path } => {
            let hooks = HooksManager::new(path);
            hooks.uninstall()
        }
        HooksAction::Run { path } => {
            let hooks = HooksManager::new(path);
            hooks.run()
        }
    }
}
