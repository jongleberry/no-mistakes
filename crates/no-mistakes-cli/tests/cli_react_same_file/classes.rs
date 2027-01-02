use super::{Command, PathBuf};
use serde_json::Value;

fn report(args: &[&str]) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/selected-fetch/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .arg("react")
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn class_render_and_memo_identity() {
    for file in ["Local.tsx", "Grouped.tsx", "Observer.tsx"] {
        let rows = report(&["analyze", file, "--json"]);
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), if file == "Local.tsx" { 6 } else { 1 });
        for row in rows {
            let name = row["name"].as_str().unwrap();
            let (expected, memo) = match (file, name) {
                ("Grouped.tsx", _) => (vec!["GET /grouped"], true),
                ("Observer.tsx", _) => (vec!["GET /observer"], false),
                (_, "Declaration" | "Expression") => (vec!["GET /init", "GET /render"], false),
                (_, "Uncertain") => (vec![], false),
                (_, "Panel" | "Alias" | "default") => (vec!["GET /local"], true),
                _ => panic!("unexpected component {row}"),
            };
            let shapes: Vec<_> = row["fetches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|fetch| fetch["shape"].as_str().unwrap())
                .collect();
            assert_eq!(shapes, expected, "{row}");
            assert_eq!(row["usesMemo"], memo, "{row}");
            assert_eq!(
                row["inheritedFromChildren"]["incompleteFiles"][0]["reason"].as_str(),
                (name == "Uncertain").then_some("missing-facts"),
                "{row}"
            );
        }
    }
}

#[test]
fn unresolved_star_preserves_fetch_and_warning() {
    let result = report(&["usages", "partial.ts#Button", "--format", "json"]);
    assert_eq!(result["target"]["fetches"][0]["shape"], "GET /button");
    assert_eq!(result["incompleteFiles"][0]["reason"], "missing-facts");
}

#[test]
fn wrapped_class_render_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/selected-fetch/fixture");
    for file in ["Constructor.tsx", "Mount.tsx"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["react", "analyze", file, "--json", "--root"])
            .arg(&root)
            .output()
            .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), 5, "{file}: {rows:?}");
        for row in rows {
            let expected = match row["name"].as_str().unwrap() {
                "default" => Some("GET /default"),
                "Named" => {
                    assert_eq!(row["usesMemo"], true);
                    Some("GET /named")
                }
                "Nested" => Some("GET /nested"),
                "Parent" => {
                    assert_eq!(row["inheritedFromChildren"]["usesMemo"], true);
                    assert_eq!(row["inheritedFromChildren"]["hasFetch"], true, "{row}");
                    None
                }
                "Factory" => None,
                _ => panic!("unexpected component {row}"),
            };
            let fetches = row["fetches"].as_array().unwrap();
            assert_eq!(fetches.len(), usize::from(expected.is_some()), "{row}");
            assert_eq!(
                fetches.first().map(|f| f["shape"].as_str().unwrap()),
                expected,
                "{row}"
            );
            assert!(
                row["inheritedFromChildren"]["incompleteFiles"].is_null(),
                "{row}"
            );
        }
    }
}

#[test]
fn class_field_timing() {
    let rows = report(&["analyze", "Fields.tsx", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 8);
    for row in rows {
        let mut shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|fetch| fetch["shape"].as_str().unwrap())
            .collect();
        shapes.sort_unstable();
        let expected = match row["name"].as_str().unwrap() {
            "Declared" | "Factory" | "Accessor" => vec![],
            "Callbacks" => vec!["GET /now"],
            "Constructed" => vec!["GET /constructor", "GET /inline", "GET /local"],
            "Rendered" => vec!["GET /accessor", "GET /field"],
            "Static" => vec!["GET /block", "GET /static"],
            "Panel" => vec!["GET /render"],
            _ => panic!("unexpected component {row}"),
        };
        assert_eq!(shapes, expected, "{row}");
        assert!(
            row["inheritedFromChildren"]["incompleteFiles"].is_null(),
            "{row}"
        );
    }
}

#[test]
fn instance_render_calls_follow_the_receiver() {
    let rows = report(&["analyze", "Instances.tsx", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 7);
    for row in rows {
        let expected = match row["name"].as_str().unwrap() {
            "Direct" => "GET /direct",
            "Bound" => "GET /bound",
            "Delegated" => "GET /method",
            "Derived" => "GET /base",
            "Passed" => "GET /arrow",
            "Stored" => "GET /stored",
            "ConstructOnly" => "GET /init",
            _ => panic!("unexpected component {row}"),
        };
        assert_eq!(row["fetches"].as_array().unwrap().len(), 1, "{row}");
        assert_eq!(row["fetches"][0]["shape"], expected, "{row}");
        assert!(
            row["inheritedFromChildren"]["incompleteFiles"].is_null(),
            "{row}"
        );
    }
}

#[test]
fn instance_render_calls_report_unresolved_dispatch() {
    let rows = report(&["analyze", "UnknownInstances.tsx", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for row in rows {
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
            "{row}"
        );
    }
}

#[test]
fn class_paths_inherit_entries_and_keep_lexical_scope() {
    let rows = report(&["analyze", "Inheritance.tsx", "--profile", "ci", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 13, "{rows:?}");
    for row in rows {
        let expected = match row["name"].as_str().unwrap() {
            "Inherited" => vec!["GET /inherited"],
            "Constructed" => vec!["GET /accessor", "GET /base", "GET /child", "GET /field"],
            "Implicit" => vec!["GET /implicit"],
            "Delegated" => vec!["GET /load", "GET /super"],
            "Override" => vec!["GET /override"],
            "Inline" => vec!["GET /inline"],
            "Shadow" => vec!["GET /lexical"],
            "Factory" => vec!["GET /parameter"],
            "Block" => vec!["GET /outer"],
            "ModuleScope" => vec!["GET /module"],
            "ObjectScope" => vec!["GET /object"],
            "Arrow" => vec!["GET /arrow"],
            "SharedChild" => vec!["GET /shared"],
            _ => panic!("unexpected component {row}"),
        };
        let mut shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["shape"].as_str().unwrap())
            .collect();
        shapes.sort_unstable();
        assert_eq!(shapes, expected, "{row}");
        assert!(
            row["inheritedFromChildren"]["incompleteFiles"].is_null(),
            "{row}"
        );
    }
}

#[test]
fn class_paths_preserve_uncertainty() {
    let rows = report(&["analyze", "Selections.tsx", "--profile", "ci", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 16);
    for row in rows {
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
            "{row}"
        );
    }
    let rows = report(&["analyze", "NoRequests.tsx", "--profile", "ci", "--json"]);
    assert_eq!(rows[0]["name"], "Plain");
    assert!(
        rows[0]["inheritedFromChildren"]["incompleteFiles"].is_null(),
        "{rows}"
    );
}

#[test]
fn local_dispatch_reports_uncertain_receivers() {
    let rows = report(&["analyze", "Dispatch.tsx", "--json"]);
    assert_eq!(rows.as_array().unwrap().len(), 6, "{rows}");
    for row in rows.as_array().unwrap() {
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
            "{row}"
        );
        assert_eq!(row["fetches"], serde_json::json!([]), "{row}");
    }
}

#[test]
fn local_dispatch_ignores_unrelated_and_unused_classes() {
    let rows = report(&["analyze", "Unrelated.tsx", "--json"]);
    assert_eq!(rows.as_array().unwrap().len(), 4, "{rows}");
    for row in rows.as_array().unwrap() {
        assert!(
            row["inheritedFromChildren"]["incompleteFiles"].is_null(),
            "{row}"
        );
        assert_eq!(row["fetches"], serde_json::json!([]), "{row}");
    }
}

#[test]
fn local_dispatch_missing_namespace_target() {
    let result = report(&["usages", "namespace.ts#Panel", "--format", "json"]);
    assert_eq!(
        result["incompleteFiles"][0]["reason"], "missing-facts",
        "{result}"
    );
}

#[test]
fn review_dispatch_reassigned_members() {
    let returned = report(&["analyze", "ReturnedMember.tsx", "--json", "--profile", "ci"]);
    assert_eq!(
        returned[0]["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
        "{returned}"
    );
    let rows = report(&["analyze", "Reassigned.tsx", "--json", "--profile", "ci"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 20);
    let mut missing = Vec::new();
    for row in rows {
        if matches!(
            row["name"].as_str(),
            Some("UnrelatedMember" | "DeferredMember" | "DeferredResult" | "UnusedResult")
        ) {
            assert!(
                row["inheritedFromChildren"]["incompleteFiles"].is_null(),
                "{row}"
            );
            assert_eq!(row["fetches"], serde_json::json!([]), "{row}");
            continue;
        }
        if row["name"] == "RefResult" {
            assert_eq!(row["fetches"][0]["shape"], "GET /load", "{row}");
            continue;
        }
        if row["name"] == "Iteration" {
            continue;
        }
        if row["inheritedFromChildren"]["incompleteFiles"][0]["reason"] != "missing-facts" {
            missing.push(&row["name"]);
        }
    }
    assert!(missing.is_empty(), "lost alternatives in {missing:?}");
}

#[test]
fn review_dispatch_array_iteration() {
    let rows = report(&["analyze", "Reassigned.tsx", "--json"]);
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Iteration")
        .unwrap();
    assert_eq!(row["fetches"][0]["shape"], "GET /rows", "{row}");
    assert!(
        row["inheritedFromChildren"]["incompleteFiles"].is_null(),
        "{row}"
    );
}

#[test]
fn review_dispatch_unknown_members() {
    let mut missing = Vec::new();
    for file in [
        "ImportedBase.tsx",
        "FactoryBase.tsx",
        "AssignedRender.tsx",
        "ComputedRender.tsx",
        "DynamicMethod.tsx",
        "ShadowBase.tsx",
    ] {
        let rows = report(&["analyze", file, "--json"]);
        assert_eq!(rows.as_array().unwrap().len(), 1, "{rows}");
        if rows[0]["inheritedFromChildren"]["incompleteFiles"][0]["reason"] != "missing-facts" {
            missing.push(file);
        }
    }
    assert!(missing.is_empty(), "lost candidates in {missing:?}");
}

#[test]
fn render_choices_preserve_possible_fetches() {
    let rows = report(&["analyze", "RenderChoices.tsx", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    for name in ["Pick", "Page"] {
        let row = rows.iter().find(|row| row["name"] == name).unwrap();
        assert_eq!(row["fetches"], serde_json::json!([]), "{row}");
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
            "{row}"
        );
    }
}

#[test]
fn render_choices_keep_distinct_arguments_and_selected_members() {
    let rows = report(&["analyze", "RenderNeighbors.tsx", "--json"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 7, "{rows:?}");
    for row in rows {
        let name = row["name"].as_str().unwrap();
        assert_eq!(row["fetches"], serde_json::json!([]), "{row}");
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"].as_str(),
            (name != "Sibling").then_some("missing-facts"),
            "{row}"
        );
    }
}

#[test]
fn branching_self_writes_finish_and_preserve_known_fetches() {
    // The CLI watchdog bounds execution separately from waiting for the shared lock.
    let rows = report(&[
        "analyze",
        "BranchingTree.tsx",
        "--lock-timeout",
        "0",
        "--timeout",
        "2",
        "--json",
    ]);
    assert_eq!(rows[0]["name"], "BranchingTree", "{rows}");
    let row = &rows[0];
    assert_eq!(row["fetches"].as_array().unwrap().len(), 1, "{row}");
    assert_eq!(row["fetches"][0]["shape"], "GET /root", "{row}");
    assert_eq!(
        row["inheritedFromChildren"]["incompleteFiles"][0]["reason"], "missing-facts",
        "{row}"
    );
}

#[test]
fn constructor_members_keep_render_checks_incomplete() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/selected-fetch/fixture");
    for (file, expected) in [
        ("ParamProps.tsx", 2),
        ("Show.tsx", 2),
        ("SpreadAssignment.tsx", 2),
        ("OtherAssignments.tsx", 0),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "react",
                "check",
                file,
                "--assert-no-fetch",
                "--json",
                "--profile",
                "ci",
                "--root",
            ])
            .arg(&root)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(expected), "{file}: {stderr}");
        assert_eq!(
            stderr.contains("Page calls an instance method"),
            expected == 2,
            "{file}: {stderr}"
        );
    }
}
