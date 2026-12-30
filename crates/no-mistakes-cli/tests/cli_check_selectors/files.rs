use super::{fixture_root, run_cli};
use serde_json::Value;

fn findings(args: &[&str]) -> Vec<Value> {
    let output = run_cli(&fixture_root("frameworks"), args);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report.get("incomplete").is_none(), "{report}");
    report["rules"].as_array().unwrap().clone()
}

#[test]
fn named_files_keep_inferred_framework_roots_and_exact_findings() {
    let full = findings(&["--json"]);
    for file in [
        "site/pages/api/status.ts",
        "site/app/status/route.ts",
        "store/rows.test.ts",
        "client/items.test.ts",
    ] {
        let expected: Vec<_> = full
            .iter()
            .filter(|row| row["file"] == file)
            .cloned()
            .collect();
        assert_eq!(expected.len(), 1, "{file}: {full:?}");
        assert_eq!(findings(&["--json", "--files", file]), expected, "{file}");
    }
}

#[test]
fn clean_partial_reports_disclose_coverage_except_findings_only_paths() {
    for format in ["human", "md", "github", "json", "yml", "paths"] {
        let output = run_cli(
            &fixture_root("frameworks"),
            &["--files", "client/clean.test.ts", "--format", format],
        );
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        if format == "paths" {
            assert!(text.is_empty(), "{text}");
            continue;
        }
        assert!(
            text.contains("unique-exports") && text.contains("nextjs-no-api-routes"),
            "{format}: {text}"
        );
        match format {
            "json" => assert_eq!(
                serde_json::from_str::<Value>(&text).unwrap()["partial"],
                true
            ),
            "yml" => assert!(text.contains("partial: true"), "{text}"),
            "github" => assert!(
                text.starts_with("::notice ") && text.contains("Partial check"),
                "{text}"
            ),
            _ => assert!(text.contains("Partial check"), "{text}"),
        }
    }
}

#[test]
fn excluded_files_are_all_named_even_with_a_visible_input() {
    let fixture =
        no_mistakes_core::test_support::materialize_saved_fixture(&fixture_root("frameworks"));
    git2::Repository::init(fixture.path()).unwrap();
    let output = run_cli(
        &fixture.path().to_path_buf(),
        &[
            "--files",
            "client/clean.test.ts",
            "--files",
            "ignored.test.ts",
            "--files",
            "omitted/data.test.ts",
        ],
    );
    assert!(!output.status.success(), "{output:?}");
    let message = String::from_utf8(output.stderr).unwrap();
    for expected in ["discovery excluded", "ignored.test.ts", "data.test.ts"] {
        assert!(message.contains(expected), "{message}");
    }
    assert!(!message.contains("clean.test.ts"), "{message}");
}
