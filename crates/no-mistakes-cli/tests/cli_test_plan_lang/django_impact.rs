use super::{assert_traced, fixture, paths, plan, selected, DEFAULT};

#[test]
fn literal_commands_follow_only_imported_calls_with_one_installed_owner() {
    let root = fixture("django-impact");
    let command = "shop/management/commands/tally.py";
    let callers = [
        "tests/test_alias.py",
        "tests/test_commands.py",
        "tests/test_module.py",
    ];
    assert_eq!(paths(&root, DEFAULT, "dependents", command), callers);
}

#[test]
fn computed_call_keeps_fallback_even_with_literal_callers() {
    let root = fixture("django-impact");
    let result = plan(&root, DEFAULT, "shop/management/commands/tally.py", &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(selected(&result).contains(&"tests/test_unrelated.py"));
}

#[test]
fn unresolved_owners_keep_fallback() {
    let root = fixture("django-impact");

    for unknown in [
        "shop/management/commands/shared.py",
        "other/management/commands/shared.py",
        "unused/management/commands/missing.py",
    ] {
        assert!(paths(&root, DEFAULT, "dependents", unknown).is_empty());
        let result = plan(&root, DEFAULT, unknown, &[]);
        assert_eq!(result["fallback_triggered"], true, "{result}");
    }
}

#[test]
fn settings_launcher_requests_the_suite_even_when_selected_itself() {
    let root = fixture("django-impact");
    let launcher = "tests/runtests.py";
    let result = plan(&root, DEFAULT, launcher, &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(result["fallback_reason"]
        .as_str()
        .unwrap()
        .contains(launcher));
    assert_eq!(selected(&result).len(), 5);
    assert!(selected(&result).contains(&launcher));
}

#[test]
fn installed_apps_are_scoped_to_the_configured_package() {
    let root = fixture("django-settings-impact");
    for package in ["known", "dynamic", "conflict"] {
        let command = format!("{package}/shop/management/commands/tally.py");
        let callers = paths(&root, DEFAULT, "dependents", &command);
        if package != "dynamic" {
            let test = format!("{package}/test_shop.py");
            assert_eq!(callers, [test.as_str()]);
            assert_traced(&root, DEFAULT, &command, &[&test]);
        } else {
            assert!(callers.is_empty(), "{callers:?}");
        }
    }
}

#[test]
fn unpacked_and_computed_keyword_names_keep_fallback_in_their_packages() {
    let root = fixture("django-settings-impact");
    for package in ["starred", "keyword"] {
        let command = format!("{package}/shop/management/commands/tally.py");
        assert_eq!(
            paths(&root, DEFAULT, "dependents", &command),
            [format!("{package}/test_literal.py")]
        );
        let result = plan(&root, DEFAULT, &command, &[]);
        assert_eq!(result["fallback_triggered"], true, "{result}");
    }
}

fn assert_command_fallback(result: serde_json::Value) {
    assert_eq!(result["fallback_triggered"], true, "{result}");
    let tests = selected(&result);
    assert!(tests.contains(&"tests/test_commands.py"));
    assert!(tests.contains(&"tests/test_unrelated.py"));
}

#[test]
fn command_impact_direct_command_helper() {
    assert_command_fallback(plan(
        &fixture("django-impact"),
        DEFAULT,
        "shop/helper.py",
        &[],
    ));
}

#[test]
fn command_impact_transitive_command_helper() {
    assert_command_fallback(plan(
        &fixture("django-impact"),
        DEFAULT,
        "shop/amount.py",
        &[],
    ));
}

#[test]
fn command_impact_deleted_command_helper() {
    let root = fixture("django-impact");
    let diff = root.join("delete.diff");
    let output = super::query(
        &root,
        DEFAULT,
        &[
            "tests",
            "plan",
            "python",
            "--full-suite-threshold=off",
            "--diff",
            diff.to_str().unwrap(),
            "--format",
            "json",
        ],
    );
    assert_command_fallback(serde_json::from_str(&output).unwrap());
}

#[test]
fn command_impact_unrelated_import_stays_traced() {
    assert_traced(
        &fixture("django-impact"),
        DEFAULT,
        "shop/calendar_label.py",
        &["tests/test_alias.py"],
    );
}

#[test]
fn command_impact_app_config_resolves_literal_owner() {
    let root = fixture("django-settings-impact");
    let command = "configured/shop/management/commands/tally.py";
    assert_eq!(
        paths(&root, DEFAULT, "dependents", command),
        ["configured/test_literal.py"]
    );
    assert_traced(&root, DEFAULT, command, &["configured/test_literal.py"]);
}

#[test]
fn command_impact_unknown_app_config_keeps_possible_callers() {
    let root = fixture("django-settings-impact");
    let command = "unresolved/shop/management/commands/tally.py";
    let result = plan(&root, DEFAULT, command, &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(selected(&result).contains(&"unresolved/test_computed.py"));
}

#[test]
fn installed_app_additions_trace_literals_and_keep_computed_callers() {
    let root = fixture("django-settings-impact");
    let command = "added/shop/management/commands/tally.py";
    let result = plan(&root, DEFAULT, command, &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(selected(&result).contains(&"added/test_computed.py"));
    assert_eq!(
        paths(&root, DEFAULT, "dependents", command),
        ["added/test_direct.py", "added/test_literal.py"]
    );
    for app in ["billing", "reports", "stock"] {
        let command = format!("added/{app}/management/commands/{app}.py");
        assert_eq!(
            paths(&root, DEFAULT, "dependents", &command),
            ["added/test_literal.py"],
            "{command}"
        );
    }
}

#[test]
fn installed_app_additions_stay_unknown_after_an_unreadable_append() {
    let root = fixture("django-settings-impact");
    let command = "uncertain/shop/management/commands/tally.py";
    let result = plan(&root, DEFAULT, command, &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(selected(&result).contains(&"uncertain/test_computed.py"));
    assert_eq!(
        paths(&root, DEFAULT, "dependents", command),
        ["uncertain/test_direct.py"]
    );
}

#[test]
fn django_gap_reexport_and_direct_caller_share_a_matched_owner() {
    let root = fixture("django-command-gaps");
    assert_traced(
        &root,
        DEFAULT,
        "shop/management/commands/tally.py",
        &["test_direct.py", "test_relay.py"],
    );
}

#[test]
fn django_gap_dynamic_apps_warn_but_only_relevant_changes_fall_back() {
    let root = fixture("django-unread-apps");
    let command = plan(&root, DEFAULT, "shop/management/commands/tally.py", &[]);
    let unrelated = plan(&root, DEFAULT, "unrelated.py", &[]);
    for result in [&command, &unrelated] {
        assert!(
            result["warnings"].as_array().unwrap().iter().any(|w| {
                w["file"] == "settings.py"
                    && w["message"].as_str().unwrap().contains("INSTALLED_APPS")
            }),
            "{result}"
        );
    }
    assert_eq!(command["fallback_triggered"], true, "{command}");
    assert!(selected(&command).contains(&"test_direct.py"));
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
    assert_eq!(selected(&unrelated), ["test_other.py"]);
}

#[test]
fn django_gap_unread_apps_without_a_local_command_caller_stay_quiet() {
    let root = fixture("django-no-command");
    let result = plan(&root, DEFAULT, "plain/base.py", &[]);
    assert_eq!(result["warnings"], serde_json::json!([]), "{result}");
    assert_eq!(result["fallback_triggered"], false, "{result}");
    assert_eq!(selected(&result), ["plain/test_base.py"]);
}

#[test]
fn django_review_agree() {
    let root = fixture("django-review-agree");
    assert_traced(
        &root,
        DEFAULT,
        "shop/management/commands/tally.py",
        &["test_direct.py"],
    );
}

#[test]
fn django_review_different() {
    let root = fixture("django-review-different");
    assert_traced(
        &root,
        DEFAULT,
        "shop/management/commands/tally.py",
        &["test_direct.py"],
    );
    assert_traced(
        &root,
        DEFAULT,
        "billing/management/commands/tally.py",
        &["test_direct.py"],
    );
}

#[test]
fn django_review_star() {
    let root = fixture("django-review-star");
    assert_traced(
        &root,
        DEFAULT,
        "shop/management/commands/tally.py",
        &["test_direct.py", "test_relay.py", "test_star.py"],
    );
}

#[test]
fn django_review_module() {
    let root = fixture("django-review-module");
    assert_traced(
        &root,
        DEFAULT,
        "shop/management/commands/tally.py",
        &["test_direct.py", "test_relay.py"],
    );
}

#[test]
fn django_unknown_star_keeps_fallback_alongside_a_direct_caller() {
    let root = fixture("django-star-unknown");
    let command = "shop/management/commands/tally.py";
    assert_eq!(
        paths(&root, DEFAULT, "dependents", command),
        ["test_direct.py"]
    );
    let result = plan(&root, DEFAULT, command, &[]);
    assert_eq!(result["fallback_triggered"], true, "{result}");
    assert!(selected(&result).contains(&"test_unknown.py"));
}

#[test]
fn django_unread_settings_reach_stderr() {
    let root = fixture("django-unread-apps");
    let command = "shop/management/commands/tally.py";
    for args in [
        vec![
            "tests",
            "plan",
            "python",
            "--changed-file",
            command,
            "--full-suite-threshold",
            "off",
            "--format",
            "paths",
        ],
        vec![
            "tests",
            "plan",
            "python",
            "--changed-file",
            command,
            "--full-suite-threshold",
            "off",
            "--format",
            "commands",
        ],
        vec!["dependents", command, "--format", "paths"],
    ] {
        let copy = crate::saved_fixture::materialize_path(&root);
        let mut full = args.clone();
        full.extend(["--root", copy.path().to_str().unwrap()]);
        let output = super::run(&full);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {stderr}");
        assert_eq!(
            stderr
                .lines()
                .filter(|line| line.contains("settings.py")
                    && line.contains("Cannot determine INSTALLED_APPS statically"))
                .count(),
            1,
            "{args:?}: {stderr}"
        );
    }
}
