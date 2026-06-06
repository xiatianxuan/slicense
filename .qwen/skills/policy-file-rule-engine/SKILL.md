---
name: policy-file-rule-engine
description: YAML/TOML policy files with allow/deny/warn rules, per-package overrides, and a check subcommand — for compliance/validation CLIs
source: auto-skill
extracted_at: '2026-06-06T09:44:36.099Z'
---

## Policy file rule engine for compliance CLIs

When a CLI needs user-defined rules beyond hardcoded presets, add a YAML/TOML policy file with a simple rule engine: `allow` / `deny` / `warn` actions at both the license level and per-package level.

### Step 1: Define the policy file schema

```yaml
# .slicense-policy.yaml
name: my-project-policy
description: "Enterprise compliance rules"

# License-level rules
rules:
  - license: MIT
    action: allow
  - license: Apache-2.0
    action: allow
  - license: GPL-3.0
    action: deny
    reason: "GPL conflicts with our proprietary license"
  - license: AGPL-3.0
    action: deny
  - license: "*"          # wildcard: catch-all
    action: warn
    reason: "Unexpected license — review manually"

# Per-package overrides (takes priority over rules)
overrides:
  - package: openssl
    license: OpenSSL
    action: allow
    reason: "OpenSSL license is FIPS-compatible"

# Behavior settings
ignore_packages:
  - dev-only-dep
fail_on_warning: false
fail_on_error: true
```

**Why this schema:** It mirrors how real compliance workflows work — global rules first, then specific exceptions. The `warn` action lets teams flag items without breaking CI. The wildcard `*` catches unlisted licenses.

### Step 2: Define the Rust structs

```rust
#[derive(Debug, Deserialize, Serialize)]
pub struct LicensePolicy {
    pub name: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
    #[serde(default)]
    pub overrides: Vec<PackageOverride>,
    #[serde(default)]
    pub fail_on_warning: bool,
    #[serde(default)]
    pub fail_on_error: bool,
    #[serde(default)]
    pub ignore_packages: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PolicyRule {
    pub license: String,      // SPDX identifier or "*"
    pub action: String,        // "allow", "deny", "warn"
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PackageOverride {
    pub package: String,       // exact package name
    pub license: String,       // the specific license to match
    pub action: String,
    pub reason: Option<String>,
}
```

**Why `#[serde(default)]` on collection fields:** YAML files often omit empty lists. Without `default`, serde would fail on a file without explicit `rules: []`.

### Step 3: Loading — support both YAML and TOML

```rust
fn load_policy(path: &PathBuf) -> Result<LicensePolicy> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read: {}", path.display()))?;

    let ext = path.extension().and_then(|e| e.to_str());
    let policy = if ext == Some("yaml") || ext == Some("yml") {
        serde_yaml::from_str(&content)
    } else {
        toml::from_str(&content)  // default to TOML
    }?;
    Ok(policy)
}
```

**Why both formats:** YAML is more readable for human-authored policy files (comments, multiline strings). TOML is more familiar to Rust/Go developers and can be parsed with fewer dependencies. Supporting both is trivial with serde.

### Step 4: The check engine

```rust
let mut violations = Vec::new();
let mut warnings = Vec::new();

for dep in &project.dependencies {
    if policy.ignore_packages.contains(&dep.name) { continue; }

    let dep_license = dep.license.as_ref()
        .map(|l| l.to_string())
        .unwrap_or_else(|| "UNKNOWN".to_string());

    // 1. Check overrides first (highest priority)
    let mut matched = false;
    for ovr in &policy.overrides {
        if ovr.package == dep.name && ovr.license == dep_license {
            matched = true;
            match ovr.action.as_str() {
                "deny" => violations.push(...),
                "warn" => warnings.push(...),
                _ => {},
            }
            break;
        }
    }
    if matched { continue; }

    // 2. Check rules (lower priority)
    for rule in &policy.rules {
        if rule.license == dep_license || rule.license == "*" {
            match rule.action.as_str() {
                "deny" => violations.push(...),
                "warn" => warnings.push(...),
                _ => {},
            }
            break;
        }
    }
}
```

**Priority order:**
1. **Ingored packages** — silently skipped
2. **Overrides** — per-package exceptions (highest)
3. **Rules** — license-level rules
4. **Wildcard `*`** — catch-all rule (lowest)

**Why overrides > rules:** In real compliance, specific exceptions to a general policy are common. A user might allow OpenSSL globally but still deny it for a specific package if that package has a problematic version.

### Step 5: The apply action — convert policy to config

```rust
async fn run_apply(path: PathBuf, policy_file: PathBuf) -> Result<()> {
    let policy = load_policy(&policy_file)?;
    let mut config = SlicenseConfig::default();

    for rule in &policy.rules {
        match rule.action.as_str() {
            "allow" => config.ci.allowed_licenses.push(rule.license.clone()),
            "deny" => config.ci.denied_licenses.push(rule.license.clone()),
            "warn" => config.custom_rules.push(CustomRule { ... }),
            _ => bail!("Unknown action '{}'", rule.action),
        }
    }
    config.ci.fail_on_warning = policy.fail_on_warning;
    config.ci.fail_on_error = policy.fail_on_error;
    config.ignore_packages = policy.ignore_packages;
    config.save(&path)?;
}
```

**Why separate `apply` and `check`:** `apply` generates a config file for use by other commands (`slicense check`, CI). `check` evaluates the policy directly against the project, which is better for one-off audits or when you don't want to persist the config.

### CLI interface

```rust
Policy {
    #[arg(default_value = ".")]
    path: PathBuf,
    #[command(subcommand)]
    action: PolicyAction,
},

enum PolicyAction {
    Apply { policy_file: PathBuf },
    Check { policy_file: PathBuf },
}
```

### Design principles

1. **Action is always `allow`/`deny`/`warn`** — three states cover all compliance scenarios
2. **Overrides take priority over rules** — specific beats general
3. **Wildcard `*` as catch-all** — prevents unlisted licenses from silently passing
4. **Both `apply` and `check` modes** — persist to config or run ad-hoc
5. **Support YAML and TOML** — user preference, same schema
6. **Output violations and warnings with context** — show package, version, license, and reason

### Anti-patterns

- Don't add a `pass` action — it's the same as not having a rule for that license
- Don't run the policy check inside a `for` loop without breaking after the first match
- Don't forget to handle the case where `rules` or `overrides` are empty
