// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::NamedTempFile;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/cargo-doctests")
}

fn macro_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-doctest-macros")
}

fn run_plan(change: &str, extra: &[&str]) -> Output {
    run_plan_in(&root(), change, extra)
}

fn run_plan_in(fixture: &Path, change: &str, extra: &[&str]) -> Output {
    let root = fixture.to_string_lossy().into_owned();
    let mut owned = vec![
        "tests".to_string(),
        "plan".to_string(),
        "cargo".to_string(),
        "--full-suite-threshold=off".to_string(),
        "--root".to_string(),
        root,
        "--changed-file".to_string(),
        change.to_string(),
    ];
    owned.extend(extra.iter().map(|arg| (*arg).to_string()));
    let args: Vec<&str> = owned.iter().map(String::as_str).collect();
    run(&args)
}

fn plan(change: &str, extra: &[&str]) -> Value {
    plan_in(&root(), change, extra)
}

fn plan_in(fixture: &Path, change: &str, extra: &[&str]) -> Value {
    let mut args = vec!["--format", "json"];
    args.extend_from_slice(extra);
    let output = run_plan_in(fixture, change, &args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn cargo_flag(target: &Value) -> Option<String> {
    let args = target["runner_args"].as_array()?;
    ["--doc", "--lib", "--test", "--bin", "--example", "--bench"]
        .iter()
        .find(|flag| args.iter().any(|arg| arg.as_str() == Some(**flag)))
        .map(|flag| (*flag).to_string())
}

fn is_doc(target: &Value) -> bool {
    cargo_flag(target).as_deref() == Some("--doc")
}

fn doc_projects(result: &Value) -> Vec<String> {
    result["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|target| is_doc(target))
        .map(|target| target["project"].as_str().unwrap().to_string())
        .collect()
}

fn selected<'a>(result: &'a Value, file: &str) -> Vec<&'a Value> {
    result["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|test| test["test_file"] == file)
        .collect()
}

fn target_flags(test: &Value) -> Vec<String> {
    let mut flags: Vec<String> = test["targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(cargo_flag)
        .collect();
    flags.sort_unstable();
    flags
}

fn write_json(value: &Value) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    serde_json::to_writer(file.as_file_mut(), value).unwrap();
    file
}

#[test]
fn changes_report_preserves_library_and_doctest_targets() {
    let result = plan(
        "quill/README.md",
        &["--changes", "reports/documents.json", "--config", "changes.yml"],
    );
    let picks = selected(&result, "quill/src/lib.rs");
    assert_eq!(picks.len(), 1, "{result}");
    assert_eq!(target_flags(picks[0]), ["--doc", "--lib"]);
    assert!(picks[0]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|reason| reason["via"] == json!(["cargo doctest"])));
    assert_eq!(selected(&result, "reader/tests/change.rs").len(), 1);
}

#[test]
fn doctest_path_warnings_reach_stderr_for_machine_formats() {
    for format in ["commands", "paths"] {
        let output = run_plan("reader/src/nested.rs", &["--format", format]);
        assert!(
            output.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("computed doc path"),
            "{format} stderr: {stderr}"
        );
    }
}

#[test]
fn build_script_fallback_selects_covered_doctests() {
    let result = plan("builder/build.rs", &[]);
    assert_eq!(doc_projects(&result), ["builder"]);
}

#[test]
fn lockfile_fallback_selects_every_eligible_doctest() {
    let result = plan("Cargo.lock", &[]);
    assert_eq!(
        doc_projects(&result),
        [
            "builder",
            "compile",
            "explicit",
            "harness",
            "missing",
            "nested",
            "panic",
            "quill",
            "reader",
            "resourced",
            "targeted",
        ]
    );
}

#[test]
fn a_non_doc_resource_read_by_the_library_selects_its_doctests() {
    let result = plan("resourced/fixtures/value.txt", &[]);
    let picks = selected(&result, "resourced/src/lib.rs");
    assert_eq!(picks.len(), 1, "{result}");
    assert_eq!(target_flags(picks[0]), ["--doc", "--lib"]);
}

#[test]
fn doctest_selections_are_added_on_top_of_file_limits() {
    let result = plan("quill/README.md", &["--limit-files", "1"]);
    assert_eq!(result["selected_tests"].as_array().unwrap().len(), 4, "{result}");
    let ordinary = selected(&result, "quill/src/lib.rs");
    assert_eq!(ordinary.len(), 1, "{result}");
    assert_eq!(target_flags(ordinary[0]), ["--doc", "--lib"]);
    let grouped: Vec<_> = result["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["selected"].as_array().unwrap())
        .map(|file| file.as_str().unwrap())
        .collect();
    assert_eq!(grouped, ["quill/src/lib.rs"]);
    for file in ["compile/src/lib.rs", "panic/src/lib.rs", "reader/src/lib.rs"] {
        let picks = selected(&result, file);
        assert_eq!(picks.len(), 1, "{result}");
        assert_eq!(target_flags(picks[0]), ["--doc"]);
    }
}

#[test]
fn unaccounted_fallback_selects_every_eligible_doctest() {
    let result = plan("notes.txt", &["--config", "fallback.yml"]);
    assert_eq!(
        doc_projects(&result),
        [
            "builder",
            "compile",
            "explicit",
            "harness",
            "missing",
            "nested",
            "panic",
            "quill",
            "reader",
            "resourced",
            "targeted",
        ]
    );
}

#[test]
fn conservative_and_extended_doctest_forms_select_their_libraries() {
    for (change, project) in [
        ("missing/src/lib.rs", "missing"),
        ("harness/src/lib.rs", "harness"),
        ("targeted/src/lib.rs", "targeted"),
        ("explicit/src/lib.rs", "explicit"),
        ("nested/src/lib.rs", "nested"),
    ] {
        let result = plan(change, &[]);
        assert_eq!(doc_projects(&result), [project], "{change}: {result}");
    }
    let ignored = plan("prose/src/lib.rs", &[]);
    assert!(doc_projects(&ignored).is_empty(), "{ignored}");
}

#[test]
fn active_workspace_features_reach_the_doctest_command() {
    let result = plan("targeted/src/extra.rs", &[]);
    let docs: Vec<_> = result["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|target| is_doc(target))
        .collect();
    assert_eq!(docs.len(), 1, "{result}");
    assert_eq!(docs[0]["project"], "targeted");
    assert_eq!(
        docs[0]["runner_args"],
        json!([
            "--manifest-path",
            "targeted/Cargo.toml",
            "-p",
            "targeted",
            "--features",
            "extra",
            "--doc"
        ])
    );
}

#[test]
fn documentation_inside_a_macro_call_selects_its_library_conservatively() {
    for project in ["macrodocs", "innerdocs"] {
        let change = format!("{project}/src/lib.rs");
        let config = format!("{project}.yml");
        let result = plan_in(&macro_root(), &change, &["--config", &config]);
        assert_eq!(doc_projects(&result), [project], "{result}");
    }
}

#[test]
fn audit_accepts_a_file_with_library_and_doctest_coverage() {
    let result = plan("quill/README.md", &[]);
    let provenance = json!({
        "checkout_revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "source_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "scope_digest": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
    });
    let plan_file = write_json(&json!({
        "schema_version": 1,
        "provenance": provenance,
        "plan": result,
        "changed_files": ["quill/README.md"],
        "changed_symbols": []
    }));
    let observations_file = write_json(&json!({
        "schema_version": 1,
        "provenance": provenance,
        "granularity": "per-test-file",
        "suite": "full",
        "complete": true,
        "tests": [{
            "test_file": "quill/src/lib.rs",
            "executed_files": ["quill/README.md"],
            "executed_symbols": [],
            "trace_complete": true
        }]
    }));
    let plan_path = plan_file.path().to_string_lossy().into_owned();
    let observations_path = observations_file.path().to_string_lossy().into_owned();
    let output = run(&[
        "tests",
        "audit",
        "--plan",
        &plan_path,
        "--observations",
        &observations_path,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report["selected_observed_tests"][0]["test_file"],
        "quill/src/lib.rs"
    );
}

#[test]
fn why_reads_the_doctest_reason_for_the_shared_file_entry() {
    let result = plan("quill/README.md", &[]);
    let plan_file = write_json(&result);
    let plan_path = plan_file.path().to_string_lossy().into_owned();
    let root = root().to_string_lossy().into_owned();
    let output = run(&[
        "tests",
        "why",
        "quill/src/lib.rs",
        "--plan",
        &plan_path,
        "--root",
        &root,
        "--changed",
        "quill/README.md",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report["quill/README.md"]
        .as_array()
        .unwrap()
        .iter()
        .any(|step| step["via"] == "cargo doctest"), "{report}");
}

#[test]
fn impacted_checks_emit_library_and_doctest_commands() {
    let root = root();
    let root_arg = root.to_string_lossy().into_owned();
    let config = root.join("impacted.yml").to_string_lossy().into_owned();
    let output = run(&[
        "impacted-checks",
        "--root",
        &root_arg,
        "--config",
        &config,
        "--changed-file",
        "quill/README.md",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let commands: Vec<Vec<String>> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["kind"] == "test")
        .map(|check| {
            check["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|arg| arg.as_str().unwrap().to_string())
                .collect()
        })
        .collect();
    assert!(!commands.is_empty(), "{report}");
    assert!(commands.iter().any(|command| command
        .windows(2)
        .any(|pair| pair == ["-p", "quill"])
        && command.iter().any(|arg| arg == "--lib")));
    assert!(commands.iter().any(|command| command
        .windows(2)
        .any(|pair| pair == ["-p", "quill"])
        && command.iter().any(|arg| arg == "--doc")));
}
