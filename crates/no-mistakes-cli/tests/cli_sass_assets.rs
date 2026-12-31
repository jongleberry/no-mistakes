// no-mistakes-disable-file test-correspondence: exercises Sass edges across graph and runner commands through the compiled CLI
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn report(root: &Path, args: &[&str]) -> Value {
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn paths(report: &Value) -> Vec<&str> {
    let mut paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    paths.sort_unstable();
    paths
}

#[test]
fn sass_assets_connect_components_to_both_runners() {
    let fixture = crate::saved_fixture::materialize("test-plan", "sass-assets");
    let root = fixture.path();
    let changed = "styles/base/_media-queries.scss";
    let forward = report(root, &["dependencies", "src/card.ts"]);
    assert_eq!(
        paths(&forward),
        [
            "src/_b.sass",
            "src/_local.scss",
            "src/a.scss",
            "src/card.scss",
            "src/extra.sass",
            "styles/base/_index.scss",
            changed
        ],
        "{forward}"
    );
    let reverse = report(root, &["dependents", changed]);
    assert_eq!(
        paths(&reverse),
        [
            "src/card.scss",
            "src/card.test.ts",
            "src/card.ts",
            "styles/base/_index.scss"
        ],
        "{reverse}"
    );
    let impact = report(root, &["impacted-checks", changed]);
    for runner in ["vitest", "jest"] {
        let plan = report(
            root,
            &[
                "tests",
                "plan",
                runner,
                "--full-suite-threshold",
                "off",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(plan["warnings"], json!([]), "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/card.test.ts",
            "{plan}"
        );
        assert!(
            impact["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|check| check["name"] == runner
                    && check["files"] == json!(["src/card.test.ts"])),
            "{impact}"
        );
    }
}

#[test]
fn sass_assets_keep_valid_edges_and_scope_failures() {
    let fixture = crate::saved_fixture::materialize("test-plan", "sass-gaps");
    let root = fixture.path();
    let forward = report(root, &["dependencies", "card.ts"]);
    let files = paths(&forward);
    for path in [
        "theme/_good.scss",
        "_broken.scss",
        "_first.scss",
        "_second.scss",
    ] {
        assert!(files.contains(&path), "{forward}");
    }
    assert!(!files.contains(&"_both.scss") && !files.contains(&"both.scss"));
    let diagnostics = forward["diagnostics"].as_array().unwrap();
    for (path, detail) in [
        ("_broken.scss", "syntax error"),
        ("ambiguous.scss", "Ambiguous"),
        ("dynamic.scss", "Interpolated"),
        ("pkg.scss", "pkg:colors"),
        ("tilde.scss", "~colors/theme"),
        ("package.scss", "@scope/colors"),
        ("deleted.scss", "deleted-partial"),
        ("_invalid-value.scss", "syntax error"),
    ] {
        assert!(
            diagnostics.iter().any(|gap| gap["file"] == path
                && gap["detail"]
                    .as_str()
                    .is_some_and(|message| message.contains(detail))),
            "{forward}"
        );
    }
    let recovered = report(root, &["dependencies", "_invalid-value.scss"]);
    assert!(paths(&recovered).contains(&"theme/_good.scss"), "{recovered}");
    let reverse = report(root, &["dependents", "theme/_good.scss"]);
    assert!(paths(&reverse).contains(&"card.ts"), "{reverse}");
    assert_ne!(reverse["diagnostics"], json!([]), "{reverse}");
    let script = report(root, &["dependents", "card.ts"]);
    assert_eq!(script["diagnostics"], json!([]), "{script}");
}

#[test]
fn sass_assets_keep_the_owner_after_a_tracked_deletion() {
    let fixture = crate::saved_fixture::materialize("test-plan", "sass-assets");
    let root = fixture.path();
    let changed = "styles/base/_media-queries.scss";
    crate::git_tracked_rule::git(root, &["init", "-q"]);
    crate::git_tracked_rule::git(root, &["add", "."]);
    std::fs::remove_file(root.join(changed)).unwrap();
    for runner in ["vitest", "jest"] {
        let plan = report(
            root,
            &[
                "tests",
                "plan",
                runner,
                "--full-suite-threshold",
                "off",
                "--changed-file",
                changed,
            ],
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/card.test.ts",
            "{plan}"
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
    }
}
