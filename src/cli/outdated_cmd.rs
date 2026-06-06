use crate::package_manager;
use crate::registry::RegistryClient;
use crate::utils::{CargoParser, CratesIoClient};
use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf) -> Result<()> {
    let project_type = package_manager::detect_project_type(&path);

    match project_type {
        package_manager::ProjectType::Cargo => {
            run_cargo_outdated(&path).await?;
        }
        package_manager::ProjectType::Npm => {
            run_registry_outdated(&path, "npm").await?;
        }
        package_manager::ProjectType::Pip => {
            run_registry_outdated(&path, "pypi").await?;
        }
        package_manager::ProjectType::Go => {
            run_registry_outdated(&path, "go").await?;
        }
        _ => {
            println!("Outdated check only supports Cargo, npm, pip, and Go ecosystems.");
        }
    }

    Ok(())
}

async fn run_cargo_outdated(path: &std::path::Path) -> Result<()> {
    let deps = CargoParser::get_all_dependencies(path)?;
    let package = CargoParser::get_package_info(path)?;

    if deps.is_empty() {
        println!("No dependencies found in Cargo.lock");
        return Ok(());
    }

    println!(
        "{} ({} {})",
        "Outdated Dependencies".bold(),
        package.name,
        package.version
    );
    println!("{}", "─".repeat(60));

    let mut client = CratesIoClient::new()?;
    let mut found = false;

    for dep in &deps {
        if dep.name == package.name && dep.version == package.version {
            continue;
        }

        match client.get_latest_version(&dep.name).await {
            Ok(Some(latest)) if latest != dep.version => {
                let current_lic = client.get_license(&dep.name, &dep.version).await?;
                let latest_lic = client.get_license(&dep.name, &latest).await?;

                let license_change = match (&current_lic, &latest_lic) {
                    (Some(c), Some(l)) if c != l => {
                        format!(" {} → {} {}", c, l, "⚠".yellow())
                    }
                    _ => String::new(),
                };

                println!(
                    "  {}: {} → {}{}",
                    dep.name,
                    dep.version.red(),
                    latest.green(),
                    license_change
                );
                found = true;
            }
            Ok(Some(_)) => {} // same version, skip
            Ok(None) => {}    // crate not on crates.io
            Err(e) => {
                eprintln!("  Failed to check {}: {}", dep.name, e);
            }
        }
    }

    if !found {
        println!("  {}", "All dependencies are up-to-date!".green());
    }

    Ok(())
}

async fn run_registry_outdated(path: &std::path::Path, ecosystem: &str) -> Result<()> {
    let project = package_manager::parse_project(path)?;

    if project.dependencies.is_empty() {
        println!("No dependencies found");
        return Ok(());
    }

    println!(
        "{} ({})",
        "Outdated Dependencies".bold(),
        ecosystem
    );
    println!("{}", "─".repeat(60));

    let registry = RegistryClient::new()?;

    for dep in &project.dependencies {
        let current_lic = dep
            .license
            .as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());

        match check_latest_version(&registry, ecosystem, &dep.name).await {
            Ok(Some(latest)) if latest != dep.version => {
                println!(
                    "  {}: {} → {} [{}]",
                    dep.name,
                    dep.version.red(),
                    latest.green(),
                    current_lic
                );
            }
            Ok(_) => {} // same version or not found
            Err(e) => {
                eprintln!("  Failed to check {}: {}", dep.name, e);
            }
        }
    }

    Ok(())
}

async fn check_latest_version(
    registry: &RegistryClient,
    ecosystem: &str,
    name: &str,
) -> Result<Option<String>> {
    match ecosystem {
        "npm" => registry.get_npm_latest_version(name).await,
        "pypi" => registry.get_pypi_latest_version(name).await,
        "go" => registry.get_go_latest_version(name).await,
        _ => Ok(None),
    }
}
