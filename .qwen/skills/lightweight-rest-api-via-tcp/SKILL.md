---
name: lightweight-rest-api-via-tcp
description: Building a lightweight REST API in Rust without external web frameworks — using TcpListener, raw HTTP parsing, JSON routing, and async per-connection handling
source: auto-skill
extracted_at: '2026-06-06T10:00:00.449Z'
---

## Building a lightweight REST API without a web framework

When you need a JSON API alongside a CLI but don't want to add a framework dependency (actix-web, axum, warp), use Rust's `std::net::TcpListener` with raw HTTP parsing. This works well for single-user tools, admin UIs, and health-check endpoints.

### Architecture: one listener, async per-connection

```
TcpListener::bind (blocking accept loop)
  │
  ├── tokio::task::spawn for each connection (async)
  │   ├── Read request into buffer
  │   ├── Parse HTTP method + path
  │   ├── Route to handler
  │   ├── Serialize JSON response
  │   └── Write response back
  └── loop
```

**Why this works:** For a development/localhost API (expected concurrency < 50), the raw TcpListener approach is simpler and faster to compile than pulling in a web framework. The existing CLI already has `serde_json` for serialization. Each connection gets its own tokio task, so slow requests don't block others.

**Avoid this for:** Public-facing APIs, high-traffic services, or anything requiring middleware (auth, rate limiting, compression). Use actix-web/axum for those.

### Step 1: The server loop

```rust
pub async fn run(path: PathBuf, port: u16) -> Result<()> {
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr)
        .with_context(|| format!("Failed to bind to {}", addr))?;

    // Print available endpoints (users need to know what's available)
    println!("REST API running at http://{}", addr);
    println!("  GET /api/health  — health check");

    // Shared state (e.g., a mutex-guarded detector that's expensive to recreate)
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
            Err(e) => eprintln!("Connection error: {}", e),
        }
    }
    Ok(())
}
```

**Key decisions:**
- **Buffer size 4096**: Sufficient for HTTP GET requests (headers are typically < 2KB). POST bodies would need a larger or dynamic buffer.
- **String::from_utf8_lossy**: Prevents a single malformed request from crashing the server.
- **tokio::task::spawn**: Each connection runs concurrently. Without this, one slow endpoint would block all others.
- **Arc\<Mutex\<detector\>\>**: The LicenseDetector is expensive to create (HTTP clients, caches). Sharing it across requests avoids recreating it.

### Step 2: Request parsing

```rust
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

// Usage:
let (method, route) = parse_request_line(request);
if method != "GET" {
    return json_response(405, json_error("Method not allowed"));
}
```

**Why this works:** HTTP request lines always start with `METHOD /path HTTP/1.1`. Splitting by whitespace reliably extracts method and path. Full header parsing (Host, Content-Type, etc.) is only needed for POST requests or routing decisions.

### Step 3: Routing + handler dispatch

```rust
match route {
    "/api/health" => json_response(200, json_ok("healthy")),
    "/api/detect" => {
        match detector.lock().await.detect(&path).await {
            Ok(project) => json_response(200, to_json_pretty(&project)),
            Err(e) => json_response(500, json_error(&e.to_string())),
        }
    }
    "/api/stats" => {
        // ... handler logic ...
    }
    _ => {
        if route.starts_with("/api/") {
            json_response(404, json_error(&format!("Unknown: {}", route)))
        } else {
            json_response(200, serde_json::json!({
                "service": "slicense API",
                "endpoints": [...]
            }).to_string())
        }
    }
}
```

**Routing rules:**
- Known API paths → handler
- `/api/*` unknown → 404
- Root `/` → list available endpoints (so users have a starting point)

### Step 4: JSON response construction

```rust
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
```

**Critical headers:**
- `Content-Type: application/json` — so browsers/curl parse as JSON
- `Content-Length` — required by HTTP/1.1 for proper framing
- `Connection: close` — simplifies connection management (no keep-alive)
- `Access-Control-Allow-Origin: *` — CORS for local development
- No `Content-Encoding` — raw JSON, no compression (complexity not worth it for local APIs)

### Step 5: JSON helpers

```rust
fn json_ok(msg: &str) -> String {
    serde_json::json!({"status": "ok", "message": msg}).to_string()
}

fn json_error(msg: &str) -> String {
    serde_json::json!({"status": "error", "message": msg}).to_string()
}

fn to_json_pretty<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
}
```

**Why consistent response format:** All endpoints return `{"status": "ok|error", "message": "...", "data": ...}`. This makes client-side error handling uniform.

### Known limitations and mitigations

| Limitation | Mitigation |
|-----------|------------|
| 4096-byte request buffer | Sufficient for GET requests. For POST, switch to reading until `\r\n\r\n` (end of headers) then Content-Length bytes. |
| No routing variables (e.g., `/api/packages/{name}`) | Parse the path manually: `if route.starts_with("/api/packages/") { let name = route.trim_start_matches("/api/packages/"); }` |
| No TLS/HTTPS | Only bind to `127.0.0.1` (localhost). Never expose to external networks. |
| HTTP/1.0 not supported | Not an issue for modern clients (curl, browsers, all HTTP libraries). |
| No browser auto-refresh | Use `open::that()` to open browser on startup. |

### When NOT to use this pattern

- Need POST/PUT/DELETE with request body parsing
- Need WebSocket support
- Expected concurrency > 100
- Need authentication/authorization
- Serving files or streaming responses
- The API is the primary product (not a sidecar to a CLI)
