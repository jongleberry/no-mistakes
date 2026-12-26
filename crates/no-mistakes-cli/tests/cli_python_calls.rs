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
        ("shop/users.py", "Status", "early.py", false),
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
