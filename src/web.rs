use crate::config::SlicenseConfig;
use crate::models::ProjectInfo;
use crate::core::ReportGenerator;
use anyhow::Result;
use colored::Colorize;
use std::net::TcpListener;

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

pub struct WebUI {
    config: SlicenseConfig,
}

impl WebUI {
    pub fn new(config: SlicenseConfig) -> Self {
        Self { config }
    }

    pub fn start(&self, project: &ProjectInfo) -> Result<()> {
        let port = self.config.web.port;
        let addr = format!("127.0.0.1:{}", port);

        let listener = TcpListener::bind(&addr)?;
        println!("{}", format!("Web UI running at http://{}", addr).green().bold());
        println!("{}", "Press Ctrl+C to stop".dimmed());

        if self.config.web.open_browser {
            let _ = open::that(format!("http://{}", addr));
        }

        let report = ReportGenerator::generate_report(project);
        // 预渲染 HTML，避免每个请求重新生成
        let html = Self::render_page(project, &report);

        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let html = html.clone();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\n\
                         Content-Type: text/html; charset=utf-8\r\n\
                         Content-Length: {}\r\n\
                         Connection: close\r\n\
                         X-Content-Type-Options: nosniff\r\n\
                         X-Frame-Options: DENY\r\n\
                         Cache-Control: no-store\r\n\
                         Content-Security-Policy: default-src 'self'; style-src 'unsafe-inline'\r\n\
                         \r\n{}",
                        html.len(),
                        html
                    );
                    use std::io::Write;
                    let _ = stream.write_all(response.as_bytes());
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                }
            }
        }

        Ok(())
    }

    fn render_page(project: &ProjectInfo, report: &crate::models::LicenseReport) -> String {
        let license_dist_rows: String = report.summary.license_distribution.iter()
            .map(|(l, c)| format!("<tr><td>{}</td><td>{}</td></tr>", html_escape(l), c))
            .collect::<Vec<_>>()
            .join("");

        let dep_rows: String = project.dependencies.iter()
            .map(|d| {
                let license = d.license.as_ref()
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "UNKNOWN".to_string());
                let direct = if d.is_direct { "✓" } else { "" };
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    html_escape(&d.name), html_escape(&d.version), html_escape(&license), direct
                )
            })
            .collect::<Vec<_>>()
            .join("");

        let copyleft_warning = if report.summary.has_copyleft {
            let escaped_pkgs: Vec<String> = report.summary.copyleft_packages.iter()
                .map(|p| html_escape(p))
                .collect();
            format!(
                "<div class='warning'>⚠️ Copyleft licenses detected: {}</div>",
                escaped_pkgs.join(", ")
            )
        } else {
            String::new()
        };

        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>slicense - {}</title>
    <style>
        * {{ margin: 0; padding: 0; box-sizing: border-box; }}
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #f5f5f5; padding: 20px; }}
        .container {{ max-width: 1200px; margin: 0 auto; }}
        .header {{ background: linear-gradient(135deg, #667eea 0%, #764ba2 100%); color: white; padding: 30px; border-radius: 10px; margin-bottom: 20px; }}
        .header h1 {{ font-size: 2em; }}
        .header p {{ opacity: 0.9; margin-top: 5px; }}
        .card {{ background: white; border-radius: 10px; padding: 20px; margin-bottom: 20px; box-shadow: 0 2px 10px rgba(0,0,0,0.1); }}
        .card h2 {{ color: #333; margin-bottom: 15px; }}
        .stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 15px; }}
        .stat {{ background: #f8f9fa; padding: 15px; border-radius: 8px; text-align: center; }}
        .stat-value {{ font-size: 2em; font-weight: bold; color: #667eea; }}
        .stat-label {{ color: #666; font-size: 0.9em; }}
        table {{ width: 100%; border-collapse: collapse; }}
        th, td {{ padding: 12px; text-align: left; border-bottom: 1px solid #eee; }}
        th {{ background: #f8f9fa; font-weight: 600; }}
        tr:hover {{ background: #f8f9fa; }}
        .warning {{ background: #fff3cd; color: #856404; padding: 15px; border-radius: 8px; margin-bottom: 15px; }}
        .badge {{ display: inline-block; padding: 3px 10px; border-radius: 12px; font-size: 0.85em; }}
        .badge-direct {{ background: #d4edda; color: #155724; }}
        .badge-transitive {{ background: #e2e3e5; color: #383d41; }}
    </style>
</head>
<body>
    <div class="container">
        <div class="header">
            <h1>📋 {}</h1>
            <p>Version: {} | License: {} | Generated: {}</p>
        </div>

        <div class="card">
            <h2>Summary</h2>
            <div class="stats">
                <div class="stat">
                    <div class="stat-value">{}</div>
                    <div class="stat-label">Total Dependencies</div>
                </div>
                <div class="stat">
                    <div class="stat-value">{}</div>
                    <div class="stat-label">Direct</div>
                </div>
                <div class="stat">
                    <div class="stat-value">{}</div>
                    <div class="stat-label">Transitive</div>
                </div>
            </div>
        </div>

        {}

        <div class="card">
            <h2>License Distribution</h2>
            <table>
                <thead><tr><th>License</th><th>Count</th></tr></thead>
                <tbody>{}</tbody>
            </table>
        </div>

        <div class="card">
            <h2>Dependencies</h2>
            <table>
                <thead><tr><th>Name</th><th>Version</th><th>License</th><th>Type</th></tr></thead>
                <tbody>{}</tbody>
            </table>
        </div>
    </div>
</body>
</html>"#,
            html_escape(&project.name),
            html_escape(&project.name),
            html_escape(&project.version),
            html_escape(&report.project_license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string())),
            report.generated_at,
            report.summary.total_dependencies,
            report.summary.direct_dependencies,
            report.summary.transitive_dependencies,
            copyleft_warning,
            license_dist_rows,
            dep_rows
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Dependency, LicenseType};

    #[test]
    fn test_render_page() {
        let project = ProjectInfo {
            name: "test".to_string(),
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
            ],
        };

        let report = ReportGenerator::generate_report(&project);
        let html = WebUI::render_page(&project, &report);

        assert!(html.contains("test"));
        assert!(html.contains("serde"));
        assert!(html.contains("MIT"));
    }
}