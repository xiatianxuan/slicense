use crate::models::ProjectInfo;
use colored::Colorize;
use std::collections::HashMap;

pub struct TreeVisualizer;

impl TreeVisualizer {
    pub fn visualize(project: &ProjectInfo) -> String {
        let mut output = String::new();

        output.push_str(&format!("{}\n", project.name.bold()));
        output.push_str(&format!("└── v{}\n", project.version));

        if let Some(license) = &project.license {
            output.push_str(&format!("    └── License: {}\n", license.to_string().cyan()));
        }

        let direct_deps: Vec<_> = project.dependencies.iter().filter(|d| d.is_direct).collect();
        let transitive_deps: Vec<_> = project.dependencies.iter().filter(|d| !d.is_direct).collect();

        if !direct_deps.is_empty() {
            output.push_str(&format!("\n{}\n", "Direct Dependencies:".bold()));
            for (i, dep) in direct_deps.iter().enumerate() {
                let is_last = i == direct_deps.len() - 1;
                let prefix = if is_last { "└── " } else { "├── " };
                let license_str = match &dep.license {
                    Some(l) => {
                        if l.is_copyleft() {
                            l.to_string().yellow().to_string()
                        } else {
                            l.to_string().green().to_string()
                        }
                    }
                    None => "UNKNOWN".red().to_string(),
                };
                output.push_str(&format!("{}{} v{} [{}]\n", prefix, dep.name, dep.version, license_str));
            }
        }

        if !transitive_deps.is_empty() {
            output.push_str(&format!("\n{}\n", "Transitive Dependencies:".bold()));
            for (i, dep) in transitive_deps.iter().enumerate() {
                let is_last = i == transitive_deps.len() - 1;
                let prefix = if is_last { "└── " } else { "├── " };
                let license_str = match &dep.license {
                    Some(l) => {
                        if l.is_copyleft() {
                            l.to_string().yellow().to_string()
                        } else {
                            l.to_string().green().to_string()
                        }
                    }
                    None => "UNKNOWN".red().to_string(),
                };
                output.push_str(&format!("{}{} v{} [{}]\n", prefix, dep.name, dep.version, license_str));
            }
        }

        output
    }

    #[allow(dead_code)]
    fn group_by_type(project: &ProjectInfo) -> HashMap<String, Vec<&crate::models::Dependency>> {
        let mut map: HashMap<String, Vec<&crate::models::Dependency>> = HashMap::new();
        for dep in &project.dependencies {
            let license_str = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            map.entry(license_str).or_default().push(dep);
        }
        map
    }

    pub fn print_tree(project: &ProjectInfo) {
        println!("{}", Self::visualize(project));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Dependency, LicenseType};

    #[test]
    fn test_tree_visualization() {
        let project = ProjectInfo {
            name: "my-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "serde".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "tokio".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "mio".to_string(),
                    version: "0.8.0".to_string(),
                    license: Some(LicenseType::Mit),
                    repository: None,
                    description: None,
                    is_direct: false,
                },
            ],
        };

        let output = TreeVisualizer::visualize(&project);
        assert!(output.contains("my-project"));
        assert!(output.contains("serde"));
        assert!(output.contains("tokio"));
        assert!(output.contains("mio"));
        assert!(output.contains("Direct Dependencies"));
        assert!(output.contains("Transitive Dependencies"));
    }
}