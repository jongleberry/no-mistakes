use super::{rules_path, Command};

fn python_report(suite: &str, args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(rules_path("forbidden-dependencies", suite, ""))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn python_visibility_keeps_resolvable_providers() {
    let report = python_report(
        "python-providers",
        &["call-sites", "shop/orders.py", "Status"],
    );
    let sites = report["callSites"].as_array().unwrap();
    for file in [
        "stars.py",
        "via_star.py",
        "use_alias.py",
        "use_child.py",
        "use_cleanup.py",
    ] {
        assert!(
            sites.iter().any(|site| site["file"] == file),
            "{file}: {report}"
        );
    }
    for file in ["use_optional.py", "use_breaks.py"] {
        let result = python_report("python-providers", &["dependencies", file, "--depth", "1"]);
        assert_eq!(result["files"].as_array().unwrap().len(), 1, "{result}");
        assert_eq!(
            result["files"][0]["via"],
            serde_json::json!(["python-import"])
        );
    }
}

#[test]
fn python_visibility_warns_only_for_unproven_providers() {
    let plan = python_report(
        "python-providers",
        &[
            "tests",
            "plan",
            "python",
            "--changed-file",
            "shop/orders.py",
        ],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    let mut files: Vec<_> = warnings
        .iter()
        .filter(|w| w["type"] == "python-import-unresolved")
        .map(|w| w["file"].as_str().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(
        files,
        [
            "breaks.py",
            "conditional_star.py",
            "conditional_write.py",
            "decorated.py",
            "fallback.py",
            "filtered.py",
            "maybe.py",
            "optional.py",
            "possible.py",
            "precedence.py",
            "reverse.py",
            "stars.py",
            "unknown.py"
        ],
        "{plan}"
    );
}

#[test]
fn python_visibility_skips_unreachable_imports() {
    let report = python_report(
        "python-unreachable",
        &["dependencies", "dead.py", "--depth", "1"],
    );
    assert_eq!(report["files"], serde_json::json!([]));
}

#[test]
fn python_visibility_distinguishes_same_named_targets_and_star_aliases() {
    for (target, line, included, excluded) in [
        ("shop/orders.py", 3, "restored.py", "overwritten.py"),
        ("shop/users.py", 4, "overwritten.py", "restored.py"),
    ] {
        let report = python_report("python-providers", &["call-sites", target, "Status"]);
        let sites = report["callSites"].as_array().unwrap();
        assert!(
            sites
                .iter()
                .any(|site| site["file"] == "both.py" && site["line"] == line),
            "{report}"
        );
        assert!(
            sites.iter().any(|site| site["file"] == included),
            "{report}"
        );
        assert!(
            !sites.iter().any(|site| site["file"] == excluded),
            "{report}"
        );
    }
}

#[test]
fn python_visibility_drops_overwritten_or_unknown_providers() {
    for (target, consumer) in [
        ("shop/orders.py", "subject.py"),
        ("hidden.py", "filtered.py"),
    ] {
        let report = python_report("python-providers", &["call-sites", target, "Status"]);
        assert!(
            !report["callSites"]
                .as_array()
                .unwrap()
                .iter()
                .any(|site| site["file"] == consumer),
            "{report}"
        );
    }
}
#[test]
fn python_visibility_resolves_ordered_and_qualified_uses() {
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
    ] {
        let report = python_report("python-providers", &["call-sites", target, name]);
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
