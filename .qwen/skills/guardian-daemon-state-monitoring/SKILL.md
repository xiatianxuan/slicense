---
name: guardian-daemon-state-monitoring
description: Background daemon that periodically snapshots state, diffs against previous snapshot, and reports changes with OS notifications
source: auto-skill
extracted_at: '2026-06-06T11:40:26.651Z'
---

## Background guardian daemon with state diffing

Building a CLI subcommand that runs as a long-lived daemon to monitor some state (e.g., dependency licenses, file changes, config drift) requires several non-trivial patterns: periodic polling, snapshot/diff comparison, runtime embedding, and OS notification.

### Architecture overview

```
loop {
    sleep(interval)
    snapshot = take_snapshot(path)
    changes = compare_snapshots(previous, snapshot)
    if !changes.is_empty() {
        report_changes(changes)
        notify_os(changes)
        previous = snapshot
        if exit_on_change { process::exit(1) }
    }
}
```

### Step 1: The run function signature

The daemon function takes standard CLI parameters plus daemon-specific ones:

```rust
pub fn run(
    path: PathBuf,
    interval: Option<u64>,      // polling interval in seconds
    notify: bool,               // whether to fire OS notifications
    exit_on_change: bool,       // exit immediately on first change (CI use)
) -> Result<()> {
```

**Why sync not async:** The daemon is a long-lived thread with periodic sleep. async doesn't help here since there's no I/O concurrency — just a simple loop. But the snapshot function may need async (e.g., network requests to registries), so we embed a tokio runtime.

### Step 2: Embed a tokio runtime in a sync function

When your snapshot logic uses async APIs (e.g., HTTP requests via reqwest), but the daemon loop is synchronous, create a runtime inside the sync function:

```rust
fn take_snapshot(path: &PathBuf) -> Result<HashMap<String, String>> {
    let rt = tokio::runtime::Runtime::new()?;  // NOT mut
    rt.block_on(async {
        let mut detector = SomeAsyncApi::new()?;
        let project = detector.detect(path).await?;
        let mut map = HashMap::new();
        for dep in &project.dependencies {
            map.insert(dep.name.clone(), dep.license.clone());
        }
        Ok(map)
    })
}
```

**Key detail:** The runtime variable is `let rt =` not `let mut rt =` — `Runtime::new()` returns a value, `block_on` takes `&self`.

### Step 3: Snapshot as HashMap

Represent state as a `HashMap<String, String>` where key is the entity name and value is the state attribute you're monitoring (e.g., license). This makes diffing trivially O(n):

```rust
fn compare_snapshots(
    old: &HashMap<String, String>,
    current: &HashMap<String, String>,
) -> Vec<Change> {
    let mut changes = Vec::new();

    // Detect additions and changes
    for (name, value) in current {
        match old.get(name) {
            None => changes.push(Change { kind: "added", .. }),
            Some(old_val) if old_val != value => changes.push(Change { kind: "changed", .. }),
            _ => {}
        }
    }

    // Detect removals
    for (name, value) in old {
        if !current.contains_key(name) {
            changes.push(Change { kind: "removed", .. });
        }
    }

    changes
}
```

**Limitation:** This detects any change but does NOT show what changed within the entity (e.g., which fields changed in a struct). For richer diffs, snapshot a `HashMap<String, SomeSerializableStruct>` and implement a custom diff.

### Step 4: OS notifications

Platform-specific notifications make the daemon useful for real-time awareness:

```rust
#[cfg(target_os = "windows")]
fn notify_os(changes: &[LicenseChange]) {
    let msg = format!("slicense: {} change(s) detected", changes.len());
    // PowerShell BurntToast or MessageBox
    let _ = std::process::Command::new("powershell")
        .args(["-Command",
            &format!("New-BurntToastNotification -Text \"{}\" 2>$null",
                msg.replace('\'', "''"))])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(not(target_os = "windows"))]
fn notify_os(changes: &[LicenseChange]) {
    let msg = format!("slicense: {} change(s) detected", changes.len());
    let _ = std::process::Command::new("notify-send")
        .args(["slicense", &msg])
        .spawn();
}
```

**Why `#[cfg]`:** Each platform has a different notification mechanism. `cfg` gates avoid runtime platform detection and the associated dependency overhead.

### Step 5: The daemon loop

```rust
let previous = Mutex::new(HashMap::new());

// Initialize with first snapshot
{
    let snapshot = take_snapshot(&path)?;
    *previous.lock().unwrap() = snapshot;
}

loop {
    std::thread::sleep(sleep_dur);

    match take_snapshot(&path) {
        Ok(current) => {
            let mut prev = previous.lock().unwrap();
            let changes = compare_snapshots(&prev, &current);
            if !changes.is_empty() {
                report(changes);
                *prev = current;
                if exit_on_change { process::exit(1); }
            }
        }
        Err(e) => eprintln!("Guardian error: {}", e),
    }
}
```

**Why Mutex:** Even in a single-threaded daemon, the Mutex signals intent. If you later add signal handling (SIGINT, SIGHUP) or concurrent notification logic, the state is already thread-safe.

### Customization points

| Parameter | Effect |
|-----------|--------|
| interval | How often to poll. Longer intervals = less noise but slower detection |
| exit_on_change | Useful for CI pipelines. Exit code 1 means "state changed" |
| notify | OS-level popup. Useful for development, distracting for servers |

### When to use this pattern

- Monitoring dependency license changes over time
- Watching for configuration drift in a project
- Detecting file system changes without a filesystem watcher library
- Any "check periodically and alert on change" scenario where push-based watchers (inotify, kqueue) are impractical
