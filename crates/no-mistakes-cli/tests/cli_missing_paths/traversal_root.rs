use super::{json, report, repository, run, Value};
use no_mistakes_core::test_support::traversal_root_fixture;

#[test]
fn missing_traversal_root_warns_only_when_absent() {
    let detail = "traversal root is missing from the working tree. \
                  Empty results cannot rule out dependencies or dependents.";
    for state in ["deleted", "renamed", "sparse", "present"] {
        let fixture = traversal_root_fixture(state);
        for command in ["dependents", "dependencies", "related"] {
            let output = run(fixture.path(), &[command, "src/value.mjs", "--json"]);
            assert!(output.status.success(), "{state} {command}: {output:?}");
            let body: Value = serde_json::from_slice(&output.stdout).unwrap();
            let stderr = String::from_utf8(output.stderr).unwrap();
            if state == "present" {
                assert_eq!(body["diagnostics"], json!([]));
                assert!(!stderr.contains("missing from the working tree"));
                continue;
            }
            assert_eq!(body["files"], json!([]));
            let diagnostics = body["diagnostics"].as_array().unwrap();
            assert!(
                diagnostics.iter().any(|item| {
                    item["kind"] == "missing-traversal-root"
                        && item["file"] == "src/value.mjs"
                        && item["detail"] == detail
                }),
                "{state}: {body}"
            );
            assert!(stderr.contains(&format!("src/value.mjs: {detail}")));
        }
    }
}

#[test]
fn a_query_accepts_new_and_deleted_files() {
    let fixture = repository();
    let root = fixture.path();
    for command in ["dependents", "dependencies", "flow", "import-usages"] {
        for path in ["src/new.ts", "src/staged.ts", "src/unstaged.ts"] {
            report(root, &[command, path, "--json"]);
        }
    }
    // The working directory is the second place a path can start from.
    let cwd = root.join("src");
    for file in ["staged.ts", "../src/staged.ts"] {
        let nested = report(&cwd, &["dependents", file, "--root", "..", "--json"]);
        assert_eq!(nested["files"], json!([]));
    }
}
