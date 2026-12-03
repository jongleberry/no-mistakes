use no_mistakes::ast::{request_parse_cache_len, with_request_parse_cache};
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::dependencies::extract::extract_import_facts_from_program_with_source;
use no_mistakes::codebase::ts_source::module_facts::extract_with_arguments;
use no_mistakes::diagnostics::{InvocationGuard, InvocationObserver};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

#[test]
fn hooks_parse_cache_and_reexports_bridge_ts_facts_into_no_mistakes() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        repo_root.join("test-cases/codebase-analysis/mixed-type-import/fixture/importer.mts");
    let source: Arc<str> = std::fs::read_to_string(&fixture).unwrap().into();

    let observer = InvocationObserver::new(true);
    let _guard = InvocationGuard::install(observer.clone());
    let session = AnalysisSession::new(Some(observer.clone()));

    with_request_parse_cache(|| {
        let (import_specifiers, call_count) = session
            .with_program(&fixture, &source, |program, _parse_error| {
                let module_facts = extract_with_arguments(program, true);
                let import_facts =
                    extract_import_facts_from_program_with_source(program, source.as_ref());
                let specifiers: Vec<String> = import_facts
                    .imports
                    .into_iter()
                    .map(|import| import.specifier)
                    .collect();
                (
                    specifiers,
                    module_facts
                        .call_arguments
                        .expect("call arguments must be collected")
                        .len(),
                )
            })
            .unwrap();

        assert!(
            import_specifiers.iter().any(|spec| spec == "./types.mts"),
            "expected ./types.mts import in {import_specifiers:?}"
        );
        assert!(call_count > 0, "expected extracted call arguments");

        // Second parse of the same path hits the request parse cache without adding a second entry.
        session
            .with_program(&fixture, &source, |program, _parse_error| {
                assert!(!program.body.is_empty());
            })
            .unwrap();
        assert_eq!(request_parse_cache_len(), 1);
    });

    // InvocationGuard::install registers the ts-facts DiagnosticsHooks, which forward work
    // metrics into InvocationObserver; the second with_program call reuses the request parse
    // cache without reparsing.
    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.requests"), Some(&2));
    assert_eq!(work.get("parse.files"), Some(&1));
    assert_eq!(work.get("facts.call_arguments.collections"), Some(&1));
}

fn extract_fixture_literals(text: &str, repo_root: &Path, probes: &mut BTreeSet<String>) {
    for prefix in ["test-cases/", "fixtures/"] {
        let mut offset = 0;
        while let Some(rel_idx) = text[offset..].find(prefix) {
            let start = offset + rel_idx;
            offset = start + prefix.len();
            let before = &text[..start];
            let Some(quote) = before.rfind('"') else {
                continue;
            };
            if !before[quote + 1..]
                .bytes()
                .all(|byte| matches!(byte, b'.' | b'/'))
            {
                continue;
            }
            let Some(end_rel) = text[start..].find('"') else {
                continue;
            };
            let candidate = &text[start..start + end_rel];
            if candidate.contains("..")
                || candidate
                    .bytes()
                    .any(|b| b.is_ascii_whitespace() || b == b'\\')
                || candidate == "test-cases/rules"
                || candidate == "fixtures/metrics/duplication"
            {
                continue;
            }
            let full = repo_root.join(candidate);
            if full.is_file() {
                probes.insert(candidate.to_owned());
            } else if full.is_dir() {
                probes.insert(format!("{}/probe.ts", candidate.trim_end_matches('/')));
            }
        }
    }
    let marker = "rule_fixture_root(\"";
    let mut offset = 0;
    while let Some(rel_idx) = text[offset..].find(marker) {
        let start = offset + rel_idx + marker.len();
        offset = start;
        let Some(end_rel) = text[start..].find('"') else {
            continue;
        };
        let rule = &text[start..start + end_rel];
        if rule.contains("..") {
            continue;
        }
        let after_call = text[start + end_rel + 1..].trim_start();
        let after_paren = after_call
            .strip_prefix(')')
            .unwrap_or(after_call)
            .trim_start();
        let subdir = after_paren
            .strip_prefix(".with_file_name(\"")
            .and_then(|rest| rest.split('"').next())
            .unwrap_or("fixture");
        let base = format!("test-cases/rules/{}", rule.trim_end_matches('/'));
        let full = repo_root.join(&base);
        if full.join(subdir).is_dir() {
            probes.insert(format!("{base}/{subdir}/probe.ts"));
        } else if full.is_dir() {
            probes.insert(format!("{base}/probe.ts"));
        }
    }
    let crate_fixture_marker = "test_support::fixture_root(\"";
    let mut offset = 0;
    while let Some(rel_idx) = text[offset..].find(crate_fixture_marker) {
        let start = offset + rel_idx + crate_fixture_marker.len();
        offset = start;
        let Some(end_rel) = text[start..].find('"') else {
            continue;
        };
        let name = &text[start..start + end_rel];
        let base = format!("crates/no-mistakes/fixtures/{}", name.trim_end_matches('/'));
        if repo_root.join(&base).is_dir() {
            probes.insert(format!("{base}/probe.ts"));
        }
    }
}

fn collect_ts_facts_fixture_probes(repo_root: &Path) -> BTreeSet<String> {
    let mut stack = vec![repo_root.join("crates/no-mistakes-ts-facts/src")];
    let mut probes = BTreeSet::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            extract_fixture_literals(&text, repo_root, &mut probes);
        }
    }
    probes
}

#[test]
fn ts_facts_saved_fixtures_are_covered_by_validation_scope() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probes = collect_ts_facts_fixture_probes(&repo_root);
    assert!(
        probes.len() >= 100,
        "expected saved fixture probes from crates/no-mistakes-ts-facts/src, found {}",
        probes.len()
    );
    assert!(probes.contains(
        "test-cases/codebase-analysis/value-flow-foreign-parameter-timing/fixture/src/entry.mts"
    ));
    assert!(probes.contains(
        "test-cases/codebase-analysis/value-flow-replacement-cold/fixture/src/entry.mts"
    ));

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .arg("impacted-checks")
        .args(&probes)
        .args(["--root"])
        .arg(&repo_root)
        .args(["--generic-only", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let validation_files: BTreeSet<String> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "rust-ts-facts-validation")
        .expect("rust-ts-facts-validation must be selected")["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect();
    let missing: Vec<&String> = probes
        .iter()
        .filter(|path| !validation_files.contains(*path))
        .collect();
    assert!(
        missing.is_empty(),
        "ts-facts saved fixtures missing from rust-ts-facts-validation: {missing:?}"
    );
}
