// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{assert_fallback, gitignore_fixture, plan, selected, FIXTURE};
use serde_json::json;

#[test]
fn json_asset_keys_prove_the_exported_reader_with_symbols() {
    for variant in [
        None,
        Some("type-query-labels.txt"),
        Some("arrow-labels.txt"),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        let root = fixture.path();
        if let Some(source) = variant {
            std::fs::copy(root.join(source), root.join("src/labels.ts")).unwrap();
        }
        let files = plan(root, None, &["--diff", "edit.diff"]);
        let symbols = plan(root, None, &["--diff", "edit.diff", "--symbols"]);
        assert_eq!(
            selected(&files),
            json!(["harbor.spec.ts", "harbor.test.ts"])
        );
        assert_eq!(
            selected(&symbols),
            selected(&files),
            "{variant:?}: {symbols:#}"
        );
        assert_eq!(files["warnings"], json!([]));
        assert_eq!(symbols["warnings"], json!([]));
        if variant.is_none() {
            insta::assert_snapshot!(
                "symbol_reader_reasons",
                symbols["selected_tests"].to_string()
            );
        }
    }
}

#[test]
fn json_asset_symbol_evidence_does_not_override_opaque_reads() {
    for (source, target, reason) in [
        ("dynamic-forest.txt", "src/forest.ts", "dynamic key passed"),
        (
            "callback-forest.txt",
            "src/forest.ts",
            "untraceable reference",
        ),
        (
            "exposed-labels.txt",
            "src/labels.ts",
            "untraceable catalog access",
        ),
        (
            "outside-labels.txt",
            "src/labels.ts",
            "untraceable catalog access",
        ),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        let root = fixture.path();
        std::fs::copy(root.join(source), root.join(target)).unwrap();
        let enabled = plan(root, None, &["--diff", "edit.diff", "--symbols"]);
        let disabled = plan(
            root,
            None,
            &[
                "--diff",
                "edit.diff",
                "--symbols",
                "--config",
                "disabled.no-mistakes.yml",
            ],
        );
        assert_eq!(
            selected(&enabled),
            selected(&disabled),
            "{source}: {enabled:#}"
        );
        assert_fallback(&enabled, "labels/en.json", reason);
    }
}

#[test]
fn json_asset_nested_reader_keeps_tests_even_when_a_direct_call_matches() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    for (source, target) in [
        ("namespace-reader.txt", "src/labels.ts"),
        ("namespace-caller.txt", "src/forest.ts"),
    ] {
        std::fs::copy(root.join(source), root.join(target)).unwrap();
    }
    for symbols in [false, true] {
        let mut args = vec![
            "--diff",
            "edit.diff",
            "--config",
            "namespace.no-mistakes.yml",
        ];
        if symbols {
            args.push("--symbols");
        }
        let result = plan(root, None, &args);
        assert_eq!(
            selected(&result),
            json!([
                "forest.spec.ts",
                "forest.test.ts",
                "harbor.spec.ts",
                "harbor.test.ts"
            ])
        );
        assert_fallback(&result, "labels/en.json", "untraceable catalog access");
    }
}
