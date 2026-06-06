use crate::core::LicenseDetector;
use anyhow::{Context, Result};
use colored::Colorize;
use std::path::PathBuf;

pub async fn run(path: PathBuf, output: Option<PathBuf>, open: bool) -> Result<()> {
    let mut detector = LicenseDetector::new()?;
    let project = detector.detect(&path).await?;

    let html = generate_graph_html(&project);

    let out_path = output.unwrap_or_else(|| path.join("dependency-graph.html"));
    std::fs::write(&out_path, &html)
        .with_context(|| format!("Failed to write {}", out_path.display()))?;

    println!(
        "{} {}",
        "✓".green().bold(),
        format!("Dependency graph generated: {}", out_path.display()).bold()
    );
    println!("  {} dependencies visualized", project.dependencies.len());

    if open {
        if let Err(e) = open::that(&out_path) {
            eprintln!("  Failed to open browser: {}", e);
        }
    }

    Ok(())
}

fn generate_graph_html(project: &crate::models::ProjectInfo) -> String {
    let nodes: Vec<String> = project.dependencies.iter().map(|dep| {
        let lic = dep.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "UNKNOWN".to_string());
        let is_copyleft = dep.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false);
        let is_direct = dep.is_direct;
        let color = if lic == "UNKNOWN" {
            "#95a5a6"
        } else if is_copyleft {
            "#e74c3c"
        } else {
            "#2ecc71"
        };
        let size = if is_direct { 25 } else { 18 };
        format!(
            r#"{{ id: "{}", label: "{}", title: "{} v{}\nLicense: {}\n{}", color: "{}", size: {}, shape: "dot" }}"#,
            escape_js(&dep.name),
            escape_js(&dep.name),
            escape_js(&dep.name),
            escape_js(&dep.version),
            escape_js(&lic),
            if is_direct { "Direct" } else { "Transitive" },
            color,
            size,
        )
    }).collect::<Vec<_>>();

    let edges: Vec<String> = {
        // 模拟拓扑：将直接依赖连接到项目根节点
        let mut edges = Vec::new();
        for dep in &project.dependencies {
            if dep.is_direct {
                edges.push(format!(
                    r#"{{ from: "{}", to: "{}", arrows: "to", color: "{{ color: '#3498db' }}", dashes: true }}"#,
                    escape_js(&project.name),
                    escape_js(&dep.name),
                ));
            }
        }
        edges
    };

    let project_json = serde_json::json!({
        "name": project.name,
        "version": project.version,
        "license": project.license.as_ref().map(|l| l.to_string()),
    });

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>License Dependency Graph — {project_name}</title>
    <script type="text/javascript" src="https://cdnjs.cloudflare.com/ajax/libs/vis-network/9.1.9/standalone/umd/vis-network.min.js"></script>
    <style>
        * {{ margin: 0; padding: 0; box-sizing: border-box; }}
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #f8f9fa; }}
        #header {{ background: linear-gradient(135deg, #667eea 0%, #764ba2 100%); color: white; padding: 16px 24px; display: flex; align-items: center; justify-content: space-between; }}
        #header h1 {{ font-size: 1.3em; }}
        #header .info {{ font-size: 0.85em; opacity: 0.9; }}
        #legend {{ display: flex; gap: 16px; align-items: center; }}
        .legend-item {{ display: flex; align-items: center; gap: 6px; font-size: 0.8em; }}
        .legend-dot {{ width: 12px; height: 12px; border-radius: 50%; display: inline-block; }}
        #mynetwork {{ width: 100%; height: calc(100vh - 60px); }}
        .tooltip {{ background: rgba(0,0,0,0.8); color: white; padding: 8px 12px; border-radius: 6px; font-size: 13px; pointer-events: none; }}
    </style>
</head>
<body>
    <div id="header">
        <div>
            <h1>&#x1F4CA; {project_name} v{project_version}</h1>
            <div class="info">{total_deps} dependencies &#x2022; {direct_count} direct &#x2022; License: {project_license}</div>
        </div>
        <div id="legend">
            <span class="legend-item"><span class="legend-dot" style="background:#2ecc71"></span> Permissive</span>
            <span class="legend-item"><span class="legend-dot" style="background:#e74c3c"></span> Copyleft</span>
            <span class="legend-item"><span class="legend-dot" style="background:#95a5a6"></span> Unknown</span>
            <span class="legend-item"><span class="legend-dot" style="background:#3498db; width:0; height:0; border:2px dashed #3498db; border-radius:0"></span> Direct dep</span>
        </div>
    </div>
    <div id="mynetwork"></div>
    <script>
        var project = {project_json};

        var nodes = new vis.DataSet([
            {{ id: "{project_name}", label: "{project_name}", title: "Project: {project_name} v{project_version}\\nLicense: {project_license}", color: '#f39c12', size: 35, shape: "star", borderWidth: 3 }},
            {nodes}
        ]);

        var edges = new vis.DataSet([
            {edges}
        ]);

        var container = document.getElementById('mynetwork');
        var data = {{ nodes: nodes, edges: edges }};
        var options = {{
            physics: {{
                stabilization: {{ iterations: 100 }},
                solver: "forceAtlas2Based",
                forceAtlas2Based: {{ gravitationalConstant: -40, centralGravity: 0.005, springLength: 200, springConstant: 0.02 }}
            }},
            interaction: {{
                hover: true,
                tooltipDelay: 200,
                navigationButtons: true,
                keyboard: true
            }},
            edges: {{
                smooth: {{ type: 'continuous' }},
                color: {{ color: '#bbb', highlight: '#3498db' }}
            }},
            nodes: {{
                font: {{ size: 12, color: '#333' }},
                borderWidth: 1,
                borderWidthSelected: 2
            }}
        }};

        new vis.Network(container, data, options);
    </script>
</body>
</html>"##,
        project_name = escape_js(&project.name),
        project_version = escape_js(&project.version),
        project_license = escape_js(&project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string())),
        total_deps = project.dependencies.len(),
        direct_count = project.dependencies.iter().filter(|d| d.is_direct).count(),
        nodes = nodes.join(",\n            "),
        edges = edges.join(",\n            "),
        project_json = project_json,
    );

    html
}

fn escape_js(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
