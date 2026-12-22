//! Proof that configuring postgres-no-unbounded-sql-identifier never changes
//! what every other PostgreSQL rule reports over the saved Rust fixtures: each
//! fixture runs twice, once with the rule configured and once without, and the
//! findings, advisories and incomplete entries of every other rule must be
//! identical. The rust-sqlx-sort-direction fixture adds the review's
//! `ORDER BY id {direction} FOR UPDATE` case to the sweep.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const RULE: &str = "postgres-no-unbounded-sql-identifier";

fn fixtures() -> Vec<PathBuf> {
    let rules = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    let mut out = Vec::new();
    for rule in std::fs::read_dir(rules).unwrap().flatten() {
        if !rule.file_name().to_string_lossy().starts_with("postgres-") {
            continue;
        }
        let fixture = rule.path().join("fixture");
        let Ok(cases) = std::fs::read_dir(fixture) else {
            continue;
        };
        for case in cases.flatten() {
            let root = case.path();
            if case.file_name().to_string_lossy().starts_with("rust-")
                && root.join(".no-mistakes.yml").exists()
            {
                out.push(root);
            }
        }
    }
    out.sort();
    out
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn variants(config: &str) -> Option<(String, String)> {
    let mut yaml: serde_yaml::Value = serde_yaml::from_str(config).unwrap();
    let rules = yaml
        .get_mut("rules")?
        .as_sequence_mut()
        .expect("config rules list");
    let template = rules
        .iter()
        .find(|rule| rule["rule"].as_str() == Some(RULE))
        .cloned()
        .or_else(|| {
            rules
                .iter()
                .find(|rule| rule["options"]["importSpecifier"].as_str().is_some())
                .map(|template| {
                    let mut entry = serde_yaml::Mapping::new();
                    for key in ["scope", "include", "exclude"] {
                        if !template[key].is_null() {
                            entry.insert(key.into(), template[key].clone());
                        }
                    }
                    let mut options = serde_yaml::Mapping::new();
                    for key in [
                        "include",
                        "exclude",
                        "importSpecifier",
                        "executorNames",
                        "extraExecutorNames",
                    ] {
                        if !template["options"][key].is_null() {
                            options.insert(key.into(), template["options"][key].clone());
                        }
                    }
                    entry.insert("options".into(), options.into());
                    entry.insert("rule".into(), serde_yaml::Value::String(RULE.to_string()));
                    serde_yaml::Value::Mapping(entry)
                })
        })?;
    let mut with_rules = rules.clone();
    if !rules.iter().any(|rule| rule["rule"].as_str() == Some(RULE)) {
        with_rules.push(template);
    }
    let without_rules: Vec<serde_yaml::Value> = rules
        .iter()
        .filter(|rule| rule["rule"].as_str() != Some(RULE))
        .cloned()
        .collect();
    if without_rules.is_empty() {
        return None;
    }
    let mut with = yaml.clone();
    with["rules"] = serde_yaml::Value::Sequence(with_rules);
    yaml["rules"] = serde_yaml::Value::Sequence(without_rules);
    Some((
        serde_yaml::to_string(&with).unwrap(),
        serde_yaml::to_string(&yaml).unwrap(),
    ))
}

fn stripped(report: &Value) -> Value {
    let mut stripped = report.clone();
    // Config-level sections legitimately reflect the configured rule list:
    // the proof covers findings, advisories and incomplete entries only.
    for key in ["skills", "warnings"] {
        stripped[key] = Value::Null;
    }
    for key in ["codebase", "integration", "queues", "react", "incomplete"] {
        if stripped[key].is_null() {
            stripped[key] = Value::Array(Vec::new());
        }
    }
    for key in ["rules", "advisories"] {
        if let Some(entries) = stripped[key].as_array() {
            stripped[key] = entries
                .iter()
                .filter(|entry| entry["rule"].as_str() != Some(RULE))
                .cloned()
                .collect();
        }
    }
    if let Some(entries) = stripped["incomplete"].as_array() {
        stripped["incomplete"] = entries
            .iter()
            .filter(|entry| entry["consumer"].as_str() != Some(RULE))
            .cloned()
            .collect();
    }
    stripped
}

fn check(root: &Path, config: &Path) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args(["--format", "json"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{}: {error}: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn prove(root: &Path) -> Result<(), String> {
    let source = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let Some((with, without)) = variants(&source) else {
        return Ok(());
    };
    let scratch = std::env::temp_dir().join(format!(
        "rule-isolation-{}-{}-{}",
        std::process::id(),
        root.parent()
            .and_then(|fixture| fixture.parent())
            .and_then(|rule| rule.file_name())
            .unwrap()
            .to_string_lossy(),
        root.file_name().unwrap().to_string_lossy()
    ));
    if scratch.exists() {
        std::fs::remove_dir_all(&scratch).unwrap();
    }
    copy_tree(root, &scratch);
    std::fs::write(scratch.join("with.yml"), with).unwrap();
    std::fs::write(scratch.join("without.yml"), without).unwrap();
    let configured = stripped(&check(&scratch, &scratch.join("with.yml")));
    let plain = stripped(&check(&scratch, &scratch.join("without.yml")));
    let _ = std::fs::remove_dir_all(&scratch);
    if configured != plain {
        return Err(format!(
            "{}: other rules change when {RULE} is configured:\nwith: {configured}\nwithout: {plain}",
            root.display()
        ));
    }
    Ok(())
}

#[test]
fn other_postgres_rules_ignore_the_identifier_rule_over_every_rust_fixture() {
    let fixtures = fixtures();
    assert!(
        fixtures.len() >= 25,
        "the sweep must cover every saved Rust fixture: {}",
        fixtures.len()
    );
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for chunk in fixtures.chunks(4) {
            let send = send.clone();
            scope.spawn(move || {
                for root in chunk {
                    send.send((root.clone(), prove(root))).unwrap();
                }
            });
        }
    });
    drop(send);
    let mut compared = 0;
    let mut failures = Vec::new();
    while let Ok((root, result)) = recv.recv() {
        compared += 1;
        if let Err(message) = result {
            failures.push(format!("{message} ({})", root.display()));
        }
    }
    assert!(compared >= 25, "compared {compared}");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
