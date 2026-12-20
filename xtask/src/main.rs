use std::collections::BTreeSet;
use std::path::Path;

const LAYER_A: &[&str] = &["muxbg-server"];
const LAYER_B: &[&str] = &["muxbg-client"];
const LAYER_C: &[&str] = &[
    "muxbg-proto",
    "muxbg-config",
    "muxbg-layout",
    "muxbg-term",
    "muxbg-state",
    "muxbg-pty",
];

fn declared_dependencies(manifest: &toml::Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = manifest.get(section).and_then(|value| value.as_table()) {
            for key in table.keys() {
                names.insert(key.clone());
            }
        }
    }
    if let Some(targets) = manifest.get("target").and_then(|value| value.as_table()) {
        for target in targets.values() {
            if let Some(table) = target.as_table() {
                for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                    if let Some(deps) = table.get(section).and_then(|value| value.as_table()) {
                        for key in deps.keys() {
                            names.insert(key.clone());
                        }
                    }
                }
            }
        }
    }
    names
}

fn check_crate(root: &Path, name: &str) -> anyhow::Result<Vec<String>> {
    let path = root.join("crates").join(name).join("Cargo.toml");
    let text = std::fs::read_to_string(&path)?;
    let manifest: toml::Value = toml::from_str(&text)?;
    let deps = declared_dependencies(&manifest);
    let mut failures = Vec::new();
    if LAYER_A.contains(&name) {
        for other in LAYER_B {
            if deps.contains(*other) {
                failures.push(format!(
                    "layer violation: {name} (A) depends on {other} (B)"
                ));
            }
        }
    }
    if LAYER_B.contains(&name) {
        for other in LAYER_A {
            if deps.contains(*other) {
                failures.push(format!(
                    "layer violation: {name} (B) depends on {other} (A)"
                ));
            }
        }
    }
    if LAYER_C.contains(&name) {
        for other in LAYER_A.iter().chain(LAYER_B.iter()) {
            if deps.contains(*other) {
                failures.push(format!("layer violation: {name} (C) depends on {other}"));
            }
        }
    }
    Ok(failures)
}

fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root");
    let mut failures = Vec::new();
    for name in LAYER_A.iter().chain(LAYER_B.iter()).chain(LAYER_C.iter()) {
        failures.extend(check_crate(root, name)?);
    }
    if failures.is_empty() {
        println!("layer check passed");
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("{failure}");
        }
        anyhow::bail!("layer check failed with {} violation(s)", failures.len())
    }
}
