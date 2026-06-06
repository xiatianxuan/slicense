use crate::core::LicenseDetector;
use anyhow::{Context, Result};
use colored::Colorize;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

pub fn run(path: PathBuf, port: u16) -> Result<()> {
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).context(format!("Failed to bind to {}", addr))?;
    let path = Arc::new(path);

    println!(
        "{}",
        format!(
            "  🪝  Webhook listening on {}  (POST /check to trigger)",
            addr.cyan().bold()
        ).bold()
    );
    println!("  {}  {}", "•".dimmed(), "Ctrl+C to stop".dimmed());
    println!();

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let path = Arc::clone(&path);
                std::thread::spawn(move || {
                    handle_connection(stream, &path);
                });
            }
            Err(e) => {
                eprintln!("  {} Connection error: {}", "✗".red(), e);
            }
        }
    }

    Ok(())
}

fn handle_connection(mut stream: TcpStream, path: &PathBuf) {
    let mut buf = vec![0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(0) => return,
        Ok(n) => n,
        Err(_) => return,
    };
    let request = String::from_utf8_lossy(&buf[..n]);
    let first_line: &str = request.lines().next().unwrap_or("");

    // CORS headers
    let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type";

    // 处理 OPTIONS 预检请求
    if first_line.starts_with("OPTIONS") {
        let resp = format!("HTTP/1.1 204 No Content\r\n{}\r\n\r\n", cors);
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    // GET /health
    if first_line.starts_with("GET /health") {
        let body = serde_json::json!({
            "status": "ok",
            "version": env!("CARGO_PKG_VERSION"),
        });
        send_json(&mut stream, 200, &body.to_string(), &cors);
        return;
    }

    // POST /check
    if first_line.starts_with("POST /check") {
        // 解析 JSON body（如果有的话）
        let body_start = request.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
        let body = &request[body_start..];

        let req_body: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::json!({}));

        let check_path = req_body.get("path")
            .and_then(|v| v.as_str())
            .map(PathBuf::from)
            .unwrap_or_else(|| (*path).clone());

        // 运行检测
        let rt = tokio::runtime::Runtime::new().ok();
        let result = rt.and_then(|r| r.block_on(async {
            let mut detector = LicenseDetector::new().ok()?;
            let project = detector.detect(&check_path).await.ok()?;
            Some(project)
        }));

        match result {
            Some(project) => {
                let total = project.dependencies.len();
                let copyleft = project.dependencies.iter()
                    .filter(|d| d.license.as_ref().map(|l| l.is_copyleft()).unwrap_or(false))
                    .count();
                let unknown = project.dependencies.iter()
                    .filter(|d| d.license.is_none())
                    .count();
                let permissive = total - copyleft - unknown;

                let body = serde_json::json!({
                    "ok": true,
                    "project": project.name,
                    "total_deps": total,
                    "permissive": permissive,
                    "copyleft": copyleft,
                    "unknown": unknown,
                    "compliant": copyleft == 0 && unknown == 0,
                });
                send_json(&mut stream, 200, &body.to_string(), &cors);
            }
            None => {
                let body = serde_json::json!({
                    "ok": false,
                    "error": "Failed to detect licenses",
                });
                send_json(&mut stream, 500, &body.to_string(), &cors);
            }
        }
        return;
    }

    // 404
    let body = serde_json::json!({
        "error": "Not found",
        "endpoints": ["/health", "/check"],
    });
    send_json(&mut stream, 404, &body.to_string(), &cors);
}

fn send_json(stream: &mut TcpStream, status: u16, body: &str, cors: &str) {
    let status_text = match status {
        200 => "OK",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\n{}\r\n\r\n{}",
        status, status_text, cors, body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
