use crate::core::LicenseDetector;
use crate::core::ReportGenerator;
use anyhow::{Context, Result};
use colored::Colorize;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use serde::Serialize;

pub async fn run(path: PathBuf, port: u16) -> Result<()> {
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr)
        .with_context(|| format!("Failed to bind to {}", addr))?;

    println!(
        "{}",
        format!("slicense REST API running at http://{}", addr).green().bold()
    );
    println!("  {} /api/detect  — detect project licenses", "GET".dimmed());
    println!("  {} /api/check   — check license compatibility", "GET".dimmed());
    println!("  {} /api/stats   — project statistics", "GET".dimmed());
    println!("  {} /api/risk    — risk assessment", "GET".dimmed());
    println!("  {} /api/health  — health check", "GET".dimmed());
    println!("{}", "Press Ctrl+C to stop".dimmed());

    let _ = open::that(format!("http://{}/api/health", addr));

    let detector = Arc::new(tokio::sync::Mutex::new(LicenseDetector::new()?));

    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let detector = Arc::clone(&detector);
                let path = path.clone();

                tokio::task::spawn(async move {
                    let mut buf = [0u8; 4096];
                    match stream.read(&mut buf) {
                        Ok(n) => {
                            let request = String::from_utf8_lossy(&buf[..n]);
                            let response = handle_request(&request, &detector, &path).await;
                            let _ = stream.write_all(response.as_bytes());
                        }
                        Err(e) => {
                            let err = json_error(&format!("IO error: {}", e));
                            let _ = stream.write_all(err.as_bytes());
                        }
                    }
                });
            }
            Err(e) => {
                eprintln!("Connection error: {}", e);
            }
        }
    }

    Ok(())
}

async fn handle_request(
    request: &str,
    detector: &tokio::sync::Mutex<LicenseDetector>,
    path: &PathBuf,
) -> String {
    let (method, route) = parse_request_line(request);

    if method != "GET" {
        return json_response(405, json_error("Method not allowed"));
    }

    match route {
        "/api/health" => {
            json_response(200, json_ok("healthy"))
        }
        "/api/detect" => {
            match detector.lock().await.detect(path).await {
                Ok(project) => json_response(200, to_json_pretty(&project)),
                Err(e) => json_response(500, json_error(&e.to_string())),
            }
        }
        "/api/check" => {
            match detector.lock().await.detect(path).await {
                Ok(project) => {
                    let has_copyleft = project.dependencies.iter().any(|d| {
                        d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
                    });
                    let report = ReportGenerator::generate_report(&project);
                    json_response(200, to_json_pretty(&serde_json::json!({
                        "has_copyleft": has_copyleft,
                        "total_deps": project.dependencies.len(),
                        "summary": report.summary,
                    })))
                }
                Err(e) => json_response(500, json_error(&e.to_string())),
            }
        }
        "/api/stats" => {
            match detector.lock().await.detect(path).await {
                Ok(project) => {
                    let direct = project.dependencies.iter().filter(|d| d.is_direct).count();
                    let transitive = project.dependencies.len() - direct;
                    json_response(200, to_json_pretty(&serde_json::json!({
                        "project_name": project.name,
                        "project_version": project.version,
                        "project_license": project.license.as_ref().map(|l| l.to_string()),
                        "direct_deps": direct,
                        "transitive_deps": transitive,
                        "total_deps": project.dependencies.len(),
                    })))
                }
                Err(e) => json_response(500, json_error(&e.to_string())),
            }
        }
        "/api/risk" => {
            match detector.lock().await.detect(path).await {
                Ok(project) => {
                    let total = project.dependencies.len();
                    let copyleft = project.dependencies.iter().filter(|d| {
                        d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false)
                    }).count();
                    let unknown = project.dependencies.iter().filter(|d| d.license.is_none()).count();
                    let score = if total == 0 {
                        100
                    } else {
                        let copyleft_penalty = (copyleft as f64 / total as f64) * 40.0;
                        let unknown_penalty = (unknown as f64 / total as f64) * 30.0;
                        (100.0 - copyleft_penalty - unknown_penalty).max(0.0) as u32
                    };
                    json_response(200, to_json_pretty(&serde_json::json!({
                        "score": score,
                        "max_score": 100,
                        "copyleft_deps": copyleft,
                        "unknown_license": unknown,
                        "total_deps": total,
                        "level": if score >= 70 { "low" } else if score >= 40 { "medium" } else { "high" },
                    })))
                }
                Err(e) => json_response(500, json_error(&e.to_string())),
            }
        }
        _ => {
            if route.starts_with("/api/") {
                json_response(404, json_error(&format!("Unknown endpoint: {}", route)))
            } else {
                // Root — list available endpoints
                json_response(200, serde_json::json!({
                    "service": "slicense REST API",
                    "version": env!("CARGO_PKG_VERSION"),
                    "endpoints": [
                        "/api/health",
                        "/api/detect",
                        "/api/check",
                        "/api/stats",
                        "/api/risk",
                    ]
                }).to_string())
            }
        }
    }
}

fn parse_request_line(request: &str) -> (&str, &str) {
    let mut lines = request.lines();
    match lines.next() {
        Some(line) => {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                (parts[0], parts[1])
            } else {
                ("", "")
            }
        }
        None => ("", ""),
    }
}

fn json_response(status: u16, body: String) -> String {
    let status_text = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "Unknown",
    };
    format!(
        "HTTP/1.1 {} {}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Access-Control-Allow-Origin: *\r\n\
         \r\n{}",
        status, status_text, body.len(), body
    )
}

fn json_ok(msg: &str) -> String {
    serde_json::json!({"status": "ok", "message": msg}).to_string()
}

fn json_error(msg: &str) -> String {
    serde_json::json!({"status": "error", "message": msg}).to_string()
}

fn to_json_pretty<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
}
