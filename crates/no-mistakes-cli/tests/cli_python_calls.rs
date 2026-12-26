use super::python_report;

#[test]
fn python_visibility_resolves_ordered_and_qualified_uses() {
    let mut reports = std::collections::BTreeMap::new();
    for (target, name, consumer, expected) in [
        ("shop/orders.py", "Status", "facade_use.py", false),
        ("shop/users.py", "Status", "facade_use.py", true),
        ("shop/orders.py", "Status", "repeated.py", true),
        ("shop/users.py", "Status", "repeated.py", true),
        ("shop/orders.py", "Status", "coroutine.py", false),
        ("shop/users.py", "Status", "coroutine.py", true),
        ("shop/orders.py", "Status", "yielded.py", false),
        ("shop/users.py", "Status", "yielded.py", true),
        ("shop/orders.py", "Status", "global_write.py", false),
        ("shop/users.py", "Status", "global_write.py", true),
        ("shop/orders.py", "Status", "back_edge.py", true),
        ("shop/users.py", "Status", "back_edge.py", true),
        ("shop/users.py", "Status", "once.py", false),
        ("shop/orders.py", "Status", "conditional_star.py", false),
        ("shop/users.py", "Status", "conditional_star.py", false),
        ("shop/orders.py", "Status", "via_global.py", false),
        ("shop/users.py", "Status", "via_global.py", true),
        ("shop/orders.py", "Status", "skipped.py", true),
        ("shop/users.py", "Status", "skipped.py", false),
        ("shop/orders.py", "Status", "method.py", true),
        ("shop/users.py", "Status", "method.py", false),
        ("shop/orders.py", "Status", "possible.py", false),
        ("shop/users.py", "Status", "possible.py", false),
        ("shop/orders.py", "Status", "ternary.py", true),
        ("shop/orders.py", "Status", "class_rebind.py", true),
        ("shop/users.py", "Status", "class_rebind.py", false),
        ("shop/orders.py", "Status", "return_arm.py", true),
        ("shop/users.py", "Status", "return_arm.py", false),
        ("shop/orders.py", "Status", "return_both.py", true),
        ("shop/users.py", "Status", "return_both.py", false),
        ("shop/orders.py", "Status", "via_write.py", false),
        ("shop/users.py", "Status", "via_write.py", false),
        ("shop/orders.py", "Status", "decorated.py", false),
        ("shop/users.py", "Status", "decorated.py", false),
        ("shop/orders.py", "Status", "class_write.py", false),
        ("shop/users.py", "Status", "class_write.py", true),
        ("shop/orders.py", "Status", "nested_write.py", false),
        ("shop/users.py", "Status", "nested_write.py", true),
        ("shop/orders.py", "Status", "via_nested.py", false),
        ("shop/users.py", "Status", "via_nested.py", true),
        ("shop/orders.py", "Status", "via_hiding.py", true),
        ("hiding.py", "Status", "via_hiding.py", false),
        ("shop/orders.py", "Status", "recursive.py", true),
        ("shop/orders.py", "Status", "postponed.py", true),
        ("shop/users.py", "Status", "postponed.py", false),
        ("shop/orders.py", "Status", "empty_values.py", false),
        ("shop/users.py", "Status", "star_call.py", false),
        ("shop/orders.py", "Status", "caller_local.py", true),
        ("shop/users.py", "Status", "caller_local.py", false),
        ("shop/orders.py", "Status", "eager.py", false),
        ("shop/users.py", "Status", "eager.py", true),
        ("shop/orders.py", "Status", "empty_call.py", true),
        ("shop/users.py", "Status", "empty_call.py", false),
        ("shop/orders.py", "Status", "maybe_call.py", false),
        ("shop/users.py", "Status", "filtered_call.py", false),
        ("shop/orders.py", "Status", "early.py", true),
        ("shop/users.py", "Status", "early.py", true),
        ("shop/orders.py", "Status", "via_precedence.py", false),
        ("shop/users.py", "Status", "via_precedence.py", false),
        ("shop/orders.py", "Status", "unknown.py", false),
        ("shop/orders.py", "Status", "generator.py", false),
        ("shop/users.py", "Status", "generator.py", true),
        ("shop/orders.py", "Status", "immediate.py", true),
        ("shop/users.py", "Status", "immediate.py", false),
        ("shop/users.py", "Status", "relayed.py", true),
        ("shop/orders.py", "Status", "relayed.py", false),
        ("deleted.py", "Status", "reopened.py", true),
        ("shop/orders.py", "Status", "reopened.py", false),
        ("models.py", "Inner", "qualified.py", true),
        ("models.py", "Inner", "star_class.py", true),
    ] {
        let report = reports
            .entry((target, name))
            .or_insert_with(|| python_report("python-providers", &["call-sites", target, name]));
        assert_eq!(
            report["callSites"]
                .as_array()
                .unwrap()
                .iter()
                .any(|site| site["file"] == consumer),
            expected,
            "{consumer}: {report}"
        );
    }
}

#[test]
fn python_visibility_respects_function_and_loop_exits() {
    for (target, expected) in [
        (
            "orders.py",
            vec![
                "caller.py",
                "chain.py",
                "local.py",
                "via_list.py",
                "via_named.py",
                "via_tuple.py",
            ],
        ),
        (
            "users.py",
            vec![
                "assigned.py",
                "caller.py",
                "closure.py",
                "finalized.py",
                "immediate.py",
            ],
        ),
        ("tuple_exports.py", vec![]),
        ("named_exports.py", vec![]),
        ("list_exports.py", vec![]),
    ] {
        let report = python_report("python-flow", &["call-sites", target, "Status"]);
        let files: Vec<_> = report["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{target}: {report}");
        if let Some(index) = files.iter().position(|file| *file == "caller.py") {
            let line = if target == "orders.py" { 8 } else { 10 };
            assert_eq!(report["callSites"][index]["line"], line, "{report}");
        }
    }
    let plan = python_report(
        "python-flow",
        &["tests", "plan", "python", "--changed-file", "orders.py"],
    );
    let gaps: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["type"] == "python-import-unresolved")
        .map(|w| w["file"].as_str().unwrap())
        .collect();
    assert_eq!(gaps, ["partial.py"], "{plan}");
    for file in ["nested_break.py", "both_break.py"] {
        let report = python_report("python-flow", &["dependencies", file, "--depth", "1"]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
    }
}

#[test]
fn python_rebinding_tracks_import_and_later_providers() {
    for (target, expected) in [
        (
            "orders.py",
            vec![
                "consumer.py",
                "eager.py",
                "final.py",
                "local_alias.py",
                "nested.py",
                "repeating_outer.py",
                "replaced.py",
                "retired.py",
                "retired_callee.py",
                "single_outer.py",
                "starred.py",
            ],
        ),
        (
            "users.py",
            vec![
                "eager.py",
                "exports.py",
                "final.py",
                "repeating_outer.py",
                "starred.py",
            ],
        ),
    ] {
        let report = python_report("python-rebinding", &["call-sites", target, "Status"]);
        let files: Vec<_> = report["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{target}: {report}");
    }
}

#[test]
fn python_rebinding_keeps_production_parse_errors_out_of_fixture_selection() {
    let plan = python_report(
        "python-rebinding",
        &["tests", "plan", "python", "--changed-file", "conftest.py"],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    for (file, cause) in [("broken.py", "parse"), ("consumer.py", "__all__")] {
        assert!(
            warnings.iter().any(|w| w["file"] == file
                && w["type"] == "python-import-unresolved"
                && w["message"].as_str().unwrap().contains(cause)),
            "{plan}"
        );
    }
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "test_used.py");
}

#[test]
fn python_join_uses_the_visible_provider_on_each_path() {
    for (target, expected) in [
        (
            "orders.py",
            vec![
                ("called.py", 4),
                ("helper.py", 10),
                ("loop.py", 6),
                ("module_loop.py", 4),
                ("nested.py", 13),
                ("paths.py", 18),
                ("same.py", 13),
                ("single_dict.py", 7),
                ("single_set.py", 7),
                ("skipped.py", 8),
                ("unpack_dict.py", 7),
                ("unpack_set.py", 7),
                ("while_loop.py", 7),
            ],
        ),
        (
            "users.py",
            vec![
                ("after.py", 7),
                ("called.py", 4),
                ("helper.py", 10),
                ("loop.py", 6),
                ("module_loop.py", 4),
                ("unpack_dict.py", 7),
                ("unpack_set.py", 7),
                ("while_loop.py", 7),
            ],
        ),
    ] {
        let report = python_report("python-joins", &["call-sites", target, "Status"]);
        let sites: Vec<_> = report["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| {
                (
                    site["file"].as_str().unwrap(),
                    site["line"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(sites, expected, "{target}: {report}");
    }
    let plan = python_report(
        "python-joins",
        &["tests", "plan", "python", "--changed-file", "orders.py"],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_eq!(warnings[0]["file"], "ambiguous.py");
    assert!(warnings[0]["message"]
        .as_str()
        .unwrap()
        .contains("single binding for `api`"));
}

#[test]
fn python_deferred_helpers_keep_global_writes_local_and_revisit_surviving_functions() {
    for (target, expected) in [
        (
            "lumora.py",
            vec![
                ("both.py", 4),
                ("control.py", 8),
                ("isolated.py", 12),
                ("maybe.py", 4),
                ("retired.py", 4),
            ],
        ),
        (
            "velnix.py",
            vec![
                ("called.py", 9),
                ("chain.py", 12),
                ("idle.py", 9),
                ("isolated.py", 9),
                ("maybe.py", 4),
                ("recursive.py", 11),
            ],
        ),
    ] {
        let report = python_report("python-deferred", &["call-sites", target, "Glint"]);
        let sites: Vec<_> = report["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| {
                (
                    site["file"].as_str().unwrap(),
                    site["line"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(sites, expected, "{target}: {report}");
    }
}

#[test]
fn recursive_global_warnings_only_cover_reachable_writes() {
    let plan = python_report(
        "python-recursion",
        &["tests", "plan", "python", "--changed-file", "pebble.py"],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().all(|w| w["file"] != "postponed.py"),
        "{plan}"
    );
    for (file, names) in [
        ("writer.py", &["tiles"][..]),
        ("eager.py", &["tiles"][..]),
        ("invocations.py", &["assigned", "direct", "consumed"][..]),
        (
            "bindings.py",
            &["looped", "rebound", "annotated", "argument"][..],
        ),
        (
            "callbacks.py",
            &["defaulted", "explicit", "iterated", "anonymous"][..],
        ),
        ("unpack.py", &["direct", "tail", "choice"][..]),
        (
            "targets.py",
            &["constructed", "via_global", "before", "via_closure"][..],
        ),
        ("scopes.py", &["early", "outside", "eager"][..]),
        ("closures.py", &["via_method", "via_lambda"][..]),
        ("dispatch.py", &["decorated", "redirected", "annotated"][..]),
        (
            "captures.py",
            &["captured", "starred", "rest", "caught", "nested"][..],
        ),
    ] {
        let messages: Vec<_> = warnings
            .iter()
            .filter(|w| w["file"] == file)
            .map(|w| w["message"].as_str().unwrap())
            .collect();
        assert!(
            messages.iter().any(|m| m.contains("deeply nested")),
            "{plan}"
        );
        assert_eq!(messages.len(), names.len() + 1, "{plan}");
        for name in names {
            assert!(
                messages.iter().any(|m| m.contains(&format!("`{name}`"))),
                "{plan}"
            );
        }
    }
}

#[test]
fn recursive_global_reader_preserves_dependents_output() {
    let output = super::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(super::rules_path(
            "forbidden-dependencies",
            "python-reader",
            "",
        ))
        .args([
            "dependents",
            "pebble.py",
            "--root",
            ".",
            "--format",
            "json",
            "--lock-timeout",
            "0",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("python-import-unresolved"), "{stderr}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        r#"{"roots":["pebble.py"],"files":[],"diagnostics":[],"tsconfig_provenance":[{"importer":"pebble.py","config":null,"forced":false}]}"#
    );
}
