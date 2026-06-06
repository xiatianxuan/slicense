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

    pub fn group_by_type(project: &ProjectInfo) -> HashMap<String, Vec<&crate::models::Dependency>> {
        let mut map: HashMap<String, Vec<&crate::models::Dependency>> = HashMap::new();
        for dep in &project.dependencies {
            let license_str = dep.license.as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            map.entry(license_str).or_default().push(dep);
        }
        map
    }

    pub fn visualize_grouped(project: &ProjectInfo) -> String {
        let mut output = String::new();

        output.push_str(&format!("{}\n", project.name.bold()));
        output.push_str(&format!("└── v{}\n", project.version));

        if let Some(license) = &project.license {
            output.push_str(&format!("    └── License: {}\n\n", license.to_string().cyan()));
        }

        let grouped = Self::group_by_type(project);
        let mut licenses: Vec<_> = grouped.keys().collect();
        licenses.sort();

        for (i, license) in licenses.iter().enumerate() {
            let deps = &grouped[*license];
            let prefix = if i == licenses.len() - 1 { "└── " } else { "├── " };

            let colored_license = match license.as_str() {
                "UNKNOWN" => license.red().to_string(),
                _ => {
                    // Check if any dep with this license is copyleft
                    let is_copyleft = deps.iter().any(|d| {
                        d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
                    });
                    if is_copyleft {
                        license.yellow().to_string()
                    } else {
                        license.green().to_string()
                    }
                }
            };

            output.push_str(&format!("{}[{}] ({} deps)\n", prefix, colored_license, deps.len()));

            for (j, dep) in deps.iter().enumerate() {
                let dep_prefix = if i == licenses.len() - 1 { "    " } else { "│   " };
                let last_marker = if j == deps.len() - 1 { "└── " } else { "├── " };
                let kind = if dep.is_direct { "direct" } else { "transitive" };
                output.push_str(&format!(
                    "{}{}{} v{} [{}]\n",
                    dep_prefix, last_marker, dep.name, dep.version, kind
                ));
            }

            if i < licenses.len() - 1 {
                output.push('\n');
            }
        }

        output
    }

    pub fn print_tree(project: &ProjectInfo) {
        println!("{}", Self::visualize(project));
    }

    pub fn print_tree_grouped(project: &ProjectInfo) {
        println!("{}", Self::visualize_grouped(project));
    }

    pub fn visualize_mermaid(project: &ProjectInfo) -> String {
        let mut output = String::from("```mermaid\ngraph TD\n");
        // Project node
        let proj_lic = project
            .license
            .as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "?".to_string());
        output.push_str(&format!(
            "    PROJ[\"<b>{}</b><br/>{}<br/><i>{}</i>\"]\n",
            sanitize_for_mermaid(&project.name),
            proj_lic,
            sanitize_for_mermaid(&format!("v{}", project.version))
        ));

        let direct: Vec<_> = project.dependencies.iter().filter(|d| d.is_direct).collect();
        for dep in &direct {
            let lic = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "?".to_string());
            let dep_id = format!("DEP_{}", dep.name.replace(['-', '.', '/', '@'], "_"));
            output.push_str(&format!(
                "    {}[\"{}<br/>v{}<br/><i>{}</i>\"]\n",
                dep_id,
                sanitize_for_mermaid(&dep.name),
                dep.version,
                lic
            ));
            output.push_str(&format!("    PROJ --> {}\n", dep_id));
        }

        output.push_str("```\n");
        output
    }

    pub fn visualize_graphviz(project: &ProjectInfo) -> String {
        let mut output = String::from("digraph G {\n");
        output.push_str("    rankdir=LR;\n");
        output.push_str("    node [shape=box, style=rounded];\n\n");

        let proj_lic = project
            .license
            .as_ref()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "?".to_string());
        output.push_str(&format!(
            "    project [label=\"{}\\nv{}\\nLicense: {}\"];\n",
            project.name, project.version, proj_lic
        ));

        for dep in &project.dependencies {
            let lic = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "?".to_string());
            let node_id = format!("dep_{}", dep.name.replace(['-', '.', '/', '@'], "_"));
            let edge = if dep.is_direct { "" } else { " [style=dashed]" };
            output.push_str(&format!(
                "    {} [label=\"{}\\nv{}\\n{}\"];\n",
                node_id, dep.name, dep.version, lic
            ));
            output.push_str(&format!("    project -> {}{};\n", node_id, edge));
        }

        output.push_str("}\n");
        output
    }

    pub fn print_tree_mermaid(project: &ProjectInfo) {
        println!("{}", Self::visualize_mermaid(project));
    }

    pub fn print_tree_dot(project: &ProjectInfo) {
        println!("{}", Self::visualize_graphviz(project));
    }
}

fn sanitize_for_mermaid(s: &str) -> String {
    s.replace('"', "\\\"")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "tokio".to_string(),
                    version: "1.0.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "mio".to_string(),
                    version: "0.8.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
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

    #[test]
    fn test_group_by_type() {
        let project = ProjectInfo {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            license: None,
            dependencies: vec![
                Dependency {
                    name: "a".to_string(),
                    version: "1.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "b".to_string(),
                    version: "1.0".to_string(),
                    license: Some(LicenseType::Gpl3),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: false,
                },
            ],
        };

        let grouped = TreeVisualizer::group_by_type(&project);
        assert_eq!(grouped.len(), 2);
        assert!(grouped.contains_key("MIT"));
        assert!(grouped.contains_key("GPL-3.0"));
    }

    #[test]
    fn test_visualize_grouped() {
        let project = ProjectInfo {
            name: "test-project".to_string(),
            version: "0.1.0".to_string(),
            license: Some(LicenseType::Mit),
            dependencies: vec![
                Dependency {
                    name: "dep-a".to_string(),
                    version: "1.0".to_string(),
                    license: Some(LicenseType::Mit),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
                Dependency {
                    name: "dep-b".to_string(),
                    version: "2.0".to_string(),
                    license: Some(LicenseType::Apache2),
                    spdx_expression: None,
                    repository: None,
                    description: None,
                    is_direct: true,
                },
            ],
        };

        let output = TreeVisualizer::visualize_grouped(&project);
        assert!(output.contains("test-project"));
        assert!(output.contains("MIT"));
        assert!(output.contains("Apache-2.0"));
        assert!(output.contains("dep-a"));
        assert!(output.contains("dep-b"));
    }
}