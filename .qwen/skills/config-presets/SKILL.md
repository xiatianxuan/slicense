---
name: config-presets
description: Adding preset factory methods to a config struct — the enterprise/startup/permissive pattern for slicense
source: auto-skill
extracted_at: '2026-06-06T08:12:36.447Z'
---

## Adding config preset factory methods

When a config struct supports different policy profiles, add static factory methods that return pre-configured instances instead of forcing users to hand-edit TOML/JSON.

### Step 1: Define the presets

Identify 2-4 common profiles. For slicense, these are:

| Preset | Philosophy | Behavior |
|--------|-----------|----------|
| `enterprise` | Strict compliance | Deny GPL/AGPL, fail on warnings |
| `startup` | Pragmatic | Deny AGPL only, warn but don't block |
| `permissive` | Record only | Allow all, never fail |

**Why:** Three presets cover 90% of use cases. More than 5 creates confusion. Each preset should have a clear, one-sentence differentiator.

### Step 2: Add factory methods to the config struct

In `src/config.rs`, after the `Default` impl, add `impl SlicenseConfig { ... }` with one `pub fn` per preset:

```rust
impl SlicenseConfig {
    /// 企业预设：严格合规，禁止 copyleft
    pub fn enterprise_preset() -> Self {
        Self {
            default_license: Some("MIT".to_string()),
            ci: CiConfig {
                fail_on_warning: true,
                fail_on_error: true,
                allowed_licenses: vec!["MIT".to_string(), "Apache-2.0".to_string(), ...],
                denied_licenses: vec!["GPL-2.0".to_string(), "GPL-3.0".to_string(), "AGPL-3.0".to_string()],
            },
            ..Self::default()  // use .. or be explicit
        }
    }
}
```

**Why:** Each method returns `Self`, making them drop-in replacements for `SlicenseConfig::default()`. Use struct literal syntax (not `..Default::default()`) to make it obvious which fields differ from defaults.

### Step 3: Expose via CLI flag on `init`

Update `ConfigAction::Init` in `cli/mod.rs` to add a `--preset` flag:

```rust
Init {
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Policy preset: enterprise, startup, permissive
    #[arg(long)]
    preset: Option<String>,
},
```

**Why:** `Option<String>` — when absent, fall back to `SlicenseConfig::default()`. This preserves backward compatibility.

### Step 4: Dispatch in config_cmd.rs

```rust
ConfigAction::Init { path, preset } => {
    let config = if let Some(p) = preset {
        match p.as_str() {
            "enterprise" => SlicenseConfig::enterprise_preset(),
            "startup" => SlicenseConfig::startup_preset(),
            "permissive" => SlicenseConfig::permissive_preset(),
            _ => anyhow::bail!("Unknown preset '{}'. Use: enterprise, startup, permissive", p),
        }
    } else {
        SlicenseConfig::default()
    };
    config.save(&path)?;
    // ...
}
```

**Why:** The `else` branch calls `Default::default()`, not `generate_default()`. This keeps the preset logic self-contained — the factory method produces a complete config, ready to save.

### What NOT to do

- Don't put preset logic in `generate_default()` — that method should remain the "empty/vanilla" default
- Don't make presets modify an existing config — they should return a new one
- Don't add more than 5 presets — users can customize after init

### Testing

Each preset should have at least a smoke test:

```rust
#[test]
fn test_enterprise_preset_allows_mit() {
    let config = SlicenseConfig::enterprise_preset();
    assert!(config.ci.is_license_allowed("MIT"));
    assert!(!config.ci.is_license_allowed("GPL-3.0"));
}
```
