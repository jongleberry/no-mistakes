use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "package-json-workspace-coverage";

fn root(name: &str) -> PathBuf {
    rules_path(RULE, name, ".")
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

#[test]
fn package_json_workspace_coverage_json_matches_snapshot() {
    // Includes on `missing` repeat the old explicit file lists. Other
    // package.json files in that directory change coverage when selected.
    let services = config("packages-and-services.yml");
    let require_named = config("require-named.yml");
    let packages_and_apps = config("packages-and-apps.yml");
    assert_saved_fixture(
        "package_json_workspace_coverage",
        &[
            (
                "missing_roots",
                root("missing"),
                config("missing-selected.yml"),
            ),
            ("allowlist", root("missing"), config("allowlist.yml")),
            (
                "allowlist_relative",
                root("missing"),
                config("allowlist-relative.yml"),
            ),
            (
                "unnamed_selected",
                root("missing"),
                config("unnamed-selected.yml"),
            ),
            (
                "malformed_named",
                root("invalid-package-json"),
                require_named.clone(),
            ),
            (
                "malformed_named_advise",
                root("invalid-package-json"),
                config("require-named-advise.yml"),
            ),
            (
                "malformed_named_ignore",
                root("invalid-package-json"),
                config("require-named-ignore.yml"),
            ),
            (
                "malformed_named_covered",
                root("invalid-package-json-covered"),
                require_named.clone(),
            ),
            (
                "malformed_named_covered_advise",
                root("invalid-package-json-covered"),
                config("require-named-advise.yml"),
            ),
            (
                "malformed_named_covered_ignore",
                root("invalid-package-json-covered"),
                config("require-named-ignore.yml"),
            ),
            (
                "malformed_named_uncovered",
                root("invalid-package-json-uncovered"),
                require_named.clone(),
            ),
            (
                "malformed_named_uncovered_advise",
                root("invalid-package-json-uncovered"),
                config("require-named-advise.yml"),
            ),
            (
                "malformed_named_uncovered_ignore",
                root("invalid-package-json-uncovered"),
                config("require-named-ignore.yml"),
            ),
            (
                "malformed_named_uncovered_with_message",
                root("invalid-package-json-uncovered"),
                config("require-named-with-message.yml"),
            ),
            (
                "malformed_unnamed_uncovered",
                root("invalid-package-json-uncovered"),
                config("package-roots.yml"),
            ),
            (
                "broken_root_with_other_rule",
                root("broken-root-with-other-rule"),
                config("broken-root-with-other-rule.yml"),
            ),
            (
                "malformed_allowlisted_named",
                root("invalid-package-json-covered"),
                config("allowlist-broken-named.yml"),
            ),
            (
                "malformed_allowlisted_unnamed",
                root("invalid-package-json-covered"),
                config("allowlist-broken-unnamed.yml"),
            ),
            (
                "star_does_not_cross",
                root("unnamed-covered"),
                require_named,
            ),
            (
                "names_not_required",
                root("unnamed-covered"),
                config("package-roots.yml"),
            ),
            (
                "unmatched_pattern",
                root("unmatched-pattern"),
                packages_and_apps.clone(),
            ),
            (
                "unmatched_pattern_control",
                root("unmatched-pattern-control"),
                packages_and_apps.clone(),
            ),
            (
                "unmatched_pattern_disable_file",
                root("unmatched-pattern-disable-file"),
                packages_and_apps.clone(),
            ),
            (
                "unmatched_pattern_disable_line",
                root("unmatched-pattern-disable-line"),
                packages_and_apps,
            ),
            (
                "unmatched_package_json",
                root("unmatched-package-json"),
                config("package-roots.yml"),
            ),
            // An allowlist entry names a package, not the file that declares the workspaces.
            (
                "allowlisted_workspace_file",
                root("unmatched-package-json"),
                config("allowlist-workspace-file.yml"),
            ),
            (
                "allowlisted_pnpm_workspace",
                root("unmatched-pattern"),
                config("allowlist-pnpm-workspace.yml"),
            ),
            (
                "included_package_globs",
                root("included-packages"),
                services.clone(),
            ),
            (
                "duplicate_packages",
                root("duplicate-packages"),
                services.clone(),
            ),
            (
                "duplicate_narrowed",
                root("duplicate-packages"),
                config("duplicate-narrow.yml"),
            ),
            (
                "delegated_omitted",
                root("delegated-omitted"),
                services.clone(),
            ),
            ("unreadable_packages", root("unreadable-packages"), services),
            (
                "scoped_present",
                root("scoped-app"),
                config("scoped-present.yml"),
            ),
            (
                "scoped_packages_only",
                root("scoped-app"),
                config("scoped-packages-only.yml"),
            ),
            (
                "bun_brace_extglob",
                root("bun-brace-extglob"),
                config("bun-brace-extglob.yml"),
            ),
            (
                "bun_brace_extglob_uncovered",
                root("bun-brace-extglob"),
                config("bun-brace-extglob-uncovered.yml"),
            ),
            (
                "bun_brace_extglob_unmatched",
                root("bun-brace-extglob-unmatched"),
                config("bun-brace-extglob-uncovered.yml"),
            ),
            (
                "stale_roots_pass",
                root("stale-roots"),
                config("stale-roots-pass.yml"),
            ),
            (
                "stale_roots_fail",
                root("stale-roots"),
                config("stale-roots-fail.yml"),
            ),
            (
                "stale_roots_pkg_json",
                root("stale-roots-pkg-json"),
                config("stale-roots-pkg-json.yml"),
            ),
            (
                "stale_roots_exclude_owner",
                root("stale-roots"),
                config("stale-roots-exclude-owner.yml"),
            ),
            (
                "stale_roots_exclude_pkg_dir",
                root("stale-roots"),
                config("stale-roots-exclude-pkg-dir.yml"),
            ),
            (
                "stale_roots_projects",
                root("stale-roots"),
                config("stale-roots-projects.yml"),
            ),
            (
                "stale_roots_allowlisted",
                root("stale-roots-allowlisted"),
                config("stale-roots-allowlisted.yml"),
            ),
            (
                "unmatched_without_package_roots",
                root("unmatched-no-roots"),
                config("no-roots.yml"),
            ),
            (
                "matched_without_package_roots",
                root("unmatched-no-roots-control"),
                config("no-roots.yml"),
            ),
            (
                "empty_workspace_file",
                root("empty-workspace-file"),
                config("no-roots.yml"),
            ),
            (
                "outside_root_without_package_roots",
                root("outside-root/repo"),
                config("no-roots.yml"),
            ),
            (
                "outside_root_with_package_roots",
                root("outside-root/repo"),
                config("package-roots.yml"),
            ),
            (
                "settings_only_workspace",
                root("settings-only-workspace"),
                config("no-roots.yml"),
            ),
        ],
    );
}

#[test]
fn bun_brace_extglob_workspace_resolves_imports() {
    let fixture_root = root("bun-brace-extglob");
    let shard_entry = fixture_root.join("shards/shard-1/index.ts");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "resolve-check",
            "--root",
            fixture_root.to_str().unwrap(),
            "--format",
            "json",
            shard_entry.to_str().unwrap(),
        ])
        .output()
        .expect("run no-mistakes resolve-check");
    assert!(
        output.status.success(),
        "resolve-check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid resolve-check json");
    assert_eq!(report["allResolve"], true);
    let rows = report["imports"].as_array().unwrap();
    let core = rows
        .iter()
        .find(|row| row["specifier"] == "@demo/core")
        .expect("@demo/core import");
    assert_eq!(core["resolved"], "packages/core/index.ts");
}
