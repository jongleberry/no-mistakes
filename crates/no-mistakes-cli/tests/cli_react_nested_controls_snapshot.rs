use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "react-no-nested-buttons-and-links";

#[test]
fn check_json_snapshot_native_button_and_link_nesting() {
    let reports = assert_saved_fixture_report(
        "react_no_nested_buttons_and_links",
        &[
            (
                "markup",
                rules_path(RULE, "markup", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "rendered",
                rules_path(RULE, "rendered", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "scalar-labels",
                rules_path(RULE, "scalar-labels", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "uncertain-labels",
                rules_path(RULE, "uncertain-labels", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "proof",
                rules_path(RULE, "proof", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "configured",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "unanalyzable_report",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-report.yml"),
            ),
            (
                "unanalyzable_advise",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-advise.yml"),
            ),
            (
                "unanalyzable_ignore",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-ignore.yml"),
            ),
            (
                "parse_error",
                rules_path(RULE, "parse-error", "."),
                rules_path(RULE, "configs", "parse-error.yml"),
            ),
            (
                "shared_components",
                rules_path(RULE, "shared-components", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "shared_components_outside_include",
                rules_path(RULE, "shared-components", "."),
                rules_path(RULE, "configs", "pages-only.yml"),
            ),
            (
                "issue_9829",
                rules_path(RULE, "issue-9829", "."),
                rules_path(RULE, "issue-9829", ".no-mistakes.yml"),
            ),
            (
                "issue_8754",
                rules_path(RULE, "issue-8754", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "other_renders",
                rules_path(RULE, "other-renders", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "possible_controls",
                rules_path(RULE, "possible-controls", "."),
                rules_path(RULE, "configs", "possible-controls.yml"),
            ),
            (
                "workspace_subpath",
                rules_path(RULE, "workspace-subpath", "."),
                rules_path(RULE, "configs", "workspace-subpath.yml"),
            ),
            (
                "workspace_subpath_wrapper",
                rules_path(RULE, "workspace-subpath-wrapper", "."),
                rules_path(RULE, "configs", "workspace-subpath.yml"),
            ),
            (
                "bundler_alias",
                rules_path(RULE, "bundler-alias", "."),
                rules_path(RULE, "configs", "bundler-alias.yml"),
            ),
            (
                "import_forms",
                rules_path(RULE, "import-forms", "."),
                rules_path(RULE, "configs", "import-forms.yml"),
            ),
            (
                "wrappers_and_defaults",
                rules_path(RULE, "wrappers-and-defaults", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "unselected_uses",
                rules_path(RULE, "unselected-uses", "."),
                rules_path(RULE, "configs", "ui-only.yml"),
            ),
            (
                "dynamic_loads_and_aliases",
                rules_path(RULE, "dynamic-loads-and-aliases", "."),
                rules_path(RULE, "configs", "dynamic-loads.yml"),
            ),
            (
                "dynamic_loads_opaque",
                rules_path(RULE, "dynamic-loads-opaque", "."),
                rules_path(RULE, "configs", "ui-only.yml"),
            ),
            (
                "issue_9237_workspace",
                rules_path(RULE, "issue-9237/workspace", "."),
                rules_path(RULE, "issue-9237/workspace", "check.yml"),
            ),
            (
                "issue_9237_alias",
                rules_path(RULE, "issue-9237/alias", "."),
                rules_path(RULE, "issue-9237/alias", "check.yml"),
            ),
            (
                "issue_9237_alias_unmatched",
                rules_path(RULE, "issue-9237/alias-unmatched", "."),
                rules_path(RULE, "issue-9237/alias-unmatched", "check.yml"),
            ),
            (
                "issue_9237_glob",
                rules_path(RULE, "issue-9237/glob", "."),
                rules_path(RULE, "issue-9237/glob", "check.yml"),
            ),
            (
                "issue_9237_glob_unread",
                rules_path(RULE, "issue-9237/glob-unread", "."),
                rules_path(RULE, "issue-9237/glob-unread", "check.yml"),
            ),
            (
                "issue_9237_computed",
                rules_path(RULE, "issue-9237/computed", "."),
                rules_path(RULE, "issue-9237/computed", "check.yml"),
            ),
            (
                "issue_9237_selected",
                rules_path(RULE, "issue-9237/selected", "."),
                rules_path(RULE, "issue-9237/selected", "check.yml"),
            ),
            (
                "issue_9237_quiet_loads",
                rules_path(RULE, "issue-9237/quiet-loads", "."),
                rules_path(RULE, "issue-9237/quiet-loads", "check.yml"),
            ),
            (
                "issue_9237_exact_and_wildcard",
                rules_path(RULE, "issue-9237/exact-and-wildcard", "."),
                rules_path(RULE, "issue-9237/exact-and-wildcard", "check.yml"),
            ),
            (
                "issue_9237_dotted_module_name",
                rules_path(RULE, "issue-9237/dotted-module-name", "."),
                rules_path(RULE, "issue-9237/dotted-module-name", "check.yml"),
            ),
            (
                "issue_9237_exact_alias_and_scope",
                rules_path(RULE, "issue-9237/exact-alias-and-scope", "."),
                rules_path(RULE, "issue-9237/exact-alias-and-scope", "check.yml"),
            ),
            (
                "issue_9237_imports_redirect",
                rules_path(RULE, "issue-9237/imports-redirect", "."),
                rules_path(RULE, "issue-9237/imports-redirect", "check.yml"),
            ),
            (
                "issue_9237_root_package_prefix",
                rules_path(RULE, "issue-9237/root-package-prefix", "."),
                rules_path(RULE, "issue-9237/root-package-prefix", "check.yml"),
            ),
            (
                "issue_9237_bare_scope_prefix",
                rules_path(RULE, "issue-9237/bare-scope-prefix", "."),
                rules_path(RULE, "issue-9237/bare-scope-prefix", "check.yml"),
            ),
            (
                "issue_9237_exact_and_unbuilt_wildcard",
                rules_path(RULE, "issue-9237/exact-and-unbuilt-wildcard", "."),
                rules_path(RULE, "issue-9237/exact-and-unbuilt-wildcard", "check.yml"),
            ),
            (
                "issue_9237_exact_and_unbuilt_paths",
                rules_path(RULE, "issue-9237/exact-and-unbuilt-paths", "."),
                rules_path(RULE, "issue-9237/exact-and-unbuilt-paths", "check.yml"),
            ),
            (
                "issue_9237_narrower_paths_alias",
                rules_path(RULE, "issue-9237/narrower-paths-alias", "."),
                rules_path(RULE, "issue-9237/narrower-paths-alias", "check.yml"),
            ),
            (
                "issue_9237_require_condition",
                rules_path(RULE, "issue-9237/require-condition", "."),
                rules_path(RULE, "issue-9237/require-condition", "check.yml"),
            ),
            (
                "issue_9267_exact_only_imports",
                rules_path(RULE, "issue-9267/exact-only-imports", "."),
                rules_path(RULE, "issue-9267/exact-only-imports", "check.yml"),
            ),
            (
                "issue_9267_narrower_package_wildcards",
                rules_path(RULE, "issue-9267/narrower-package-wildcards", "."),
                rules_path(RULE, "issue-9267/narrower-package-wildcards", "check.yml"),
            ),
            (
                "issue_9267_catchall_rooted_prefix",
                rules_path(RULE, "issue-9267/catchall-rooted-prefix", "."),
                rules_path(RULE, "issue-9267/catchall-rooted-prefix", "check.yml"),
            ),
            (
                "issue_9267_narrower_alias_dir_boundary",
                rules_path(RULE, "issue-9267/narrower-alias-dir-boundary", "."),
                rules_path(RULE, "issue-9267/narrower-alias-dir-boundary", "check.yml"),
            ),
            (
                "issue_9267_unbuilt_exact_alias",
                rules_path(RULE, "issue-9267/unbuilt-exact-alias", "."),
                rules_path(RULE, "issue-9267/unbuilt-exact-alias", "check.yml"),
            ),
            (
                "issue_9267_unbuilt_exact_alias_clean",
                rules_path(RULE, "issue-9267/unbuilt-exact-alias-clean", "."),
                rules_path(RULE, "issue-9267/unbuilt-exact-alias-clean", "check.yml"),
            ),
            (
                "issue_9267_rooted_paths_alias",
                rules_path(RULE, "issue-9267/rooted-paths-alias", "."),
                rules_path(RULE, "issue-9267/rooted-paths-alias", "check.yml"),
            ),
            (
                "issue_9267_external_wildcard_with_local_imports",
                rules_path(RULE, "issue-9267/external-wildcard-with-local-imports", "."),
                rules_path(
                    RULE,
                    "issue-9267/external-wildcard-with-local-imports",
                    "check.yml",
                ),
            ),
            (
                "issue_9267_unbuilt_narrower_wildcard_clean",
                rules_path(RULE, "issue-9267/unbuilt-narrower-wildcard-clean", "."),
                rules_path(
                    RULE,
                    "issue-9267/unbuilt-narrower-wildcard-clean",
                    "check.yml",
                ),
            ),
            (
                "issue_9267_unbuilt_rooted_exact_alias",
                rules_path(RULE, "issue-9267/unbuilt-rooted-exact-alias", "."),
                rules_path(RULE, "issue-9267/unbuilt-rooted-exact-alias", "check.yml"),
            ),
            (
                "issue_9267_unbuilt_rooted_wildcard_alias",
                rules_path(RULE, "issue-9267/unbuilt-rooted-wildcard-alias", "."),
                rules_path(
                    RULE,
                    "issue-9267/unbuilt-rooted-wildcard-alias",
                    "check.yml",
                ),
            ),
            (
                "default_off",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "default-off.yml"),
            ),
        ],
        &[],
        &[],
    );
    let markup = &reports["markup"]["report"];
    assert_eq!(markup["rules"].as_array().unwrap().len(), 4);
    assert_eq!(markup["advisories"].as_array().unwrap().len(), 6);
    let scalar = &reports["scalar-labels"]["report"];
    assert_eq!(scalar["advisories"], serde_json::json!([]));
    assert_eq!(scalar["rules"], serde_json::json!([]));
    let rendered = &reports["rendered"]["report"];
    assert_eq!(rendered["rules"].as_array().unwrap().len(), 1);
    assert_eq!(rendered["rules"][0]["line"], 7);
    assert_eq!(rendered["advisories"], serde_json::json!([]));
    let configured = &reports["configured"];
    assert_eq!(configured["exitCode"], 1);
    let findings = configured["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 9);
    assert!(findings.iter().all(|finding| finding["rule"] == RULE));
    assert_eq!(
        configured["report"]["advisories"].as_array().unwrap().len(),
        12
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        21
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["unanalyzable_advise"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        9
    );
    assert_eq!(
        reports["unanalyzable_advise"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        9
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["parse_error"]["report"]["advisories"],
        serde_json::json!([])
    );
    // Components outside `include` are still followed from the selected uses.
    assert_eq!(
        reports["shared_components_outside_include"]["report"]["rules"],
        reports["shared_components"]["report"]["rules"]
    );
    assert_eq!(reports["default_off"]["exitCode"], 0);
    assert_eq!(
        reports["default_off"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn check_json_snapshot_interactive_descendants() {
    let reports = assert_saved_fixture_report(
        "react_no_nested_buttons_and_links_interactive",
        &[
            (
                "examples_off",
                rules_path(RULE, "interactive-examples", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "examples_on",
                rules_path(RULE, "interactive-examples", "."),
                rules_path(RULE, "configs", "interactive-descendants.yml"),
            ),
            (
                "interactive_off",
                rules_path(RULE, "interactive", "."),
                rules_path(RULE, "configs", "wrappers-and-defaults.yml"),
            ),
            (
                "interactive_on_advise",
                rules_path(RULE, "interactive", "."),
                rules_path(RULE, "configs", "interactive-descendants.yml"),
            ),
            (
                "interactive_on_report",
                rules_path(RULE, "interactive", "."),
                rules_path(RULE, "configs", "interactive-descendants-report.yml"),
            ),
            (
                "interactive_on_ignore",
                rules_path(RULE, "interactive", "."),
                rules_path(RULE, "configs", "interactive-descendants-ignore.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["examples_off"]["exitCode"], 0);
    assert_eq!(
        reports["examples_off"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["examples_off"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["examples_on"]["exitCode"], 1);
    assert_eq!(
        reports["examples_on"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        reports["interactive_off"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(reports["interactive_on_ignore"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(reports["interactive_on_report"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
}
