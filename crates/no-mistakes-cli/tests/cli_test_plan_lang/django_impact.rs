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
    assert_traced(&root, DEFAULT, command, &callers);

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
}

#[test]
fn installed_apps_are_scoped_to_the_configured_package() {
    let root = fixture("django-settings-impact");
    for package in ["known", "dynamic", "conflict"] {
        let command = format!("{package}/shop/management/commands/tally.py");
        let callers = paths(&root, DEFAULT, "dependents", &command);
        if package == "known" {
            assert_eq!(callers, ["known/test_shop.py"]);
        } else {
            assert!(callers.is_empty(), "{callers:?}");
        }
    }
}
