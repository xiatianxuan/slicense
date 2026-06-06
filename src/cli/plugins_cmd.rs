use crate::plugin::PluginManager;
use anyhow::Result;

pub enum PluginsAction {
    List,
    Install { name: String, url: Option<String> },
    Uninstall { name: String },
}

pub async fn run(action: PluginsAction) -> Result<()> {
    let mut manager = PluginManager::new(None)?;
    manager.load_plugins()?;

    match action {
        PluginsAction::List => {
            let plugins = manager.list_plugins();
            if plugins.is_empty() {
                println!("No plugins installed.");
            } else {
                println!("Installed plugins:");
                for plugin in plugins {
                    println!(
                        "  {} v{} — {} (by {})",
                        plugin.name, plugin.version, plugin.description, plugin.author
                    );
                }
            }
        }
        PluginsAction::Install { name, url } => {
            let url = url.unwrap_or_default();
            manager.install_plugin(&name, &url)?;
        }
        PluginsAction::Uninstall { name } => {
            manager.uninstall_plugin(&name)?;
        }
    }

    Ok(())
}
