use super::super::check_json_snapshot::assert_saved_fixture;
use super::{rule, Case};

fn production(label: &'static str, scenario: &str) -> Case {
    let dir = format!("production-dependency-declarations/{scenario}");
    rule(label, &dir, "../configs/workspace-packages.yml")
}

#[test]
fn production_dependency_declarations_json_matches_snapshot() {
    assert_saved_fixture(
        "production_dependency_declarations",
        &[
            production("undeclared", "undeclared-import"),
            production("dev_dependency", "third-party-devdependency"),
            production("dev_only_workspace", "dev-only-production-import"),
            production("relative_closure", "relative-import-closure"),
            production("type_import", "import-type-exempt"),
            production("suppressed", "suppression-honored"),
            production("suppression_forms", "suppression-forms"),
            production("test_only_importer", "test-only-importer"),
            production("computed_import", "computed-import"),
        ],
    );
}

#[test]
fn production_dependency_declarations_filters_json_matches_snapshot() {
    assert_saved_fixture(
        "production_dependency_declarations_filters",
        &[
            production("unfiltered", "include-exclude-filtering"),
            rule(
                "exclude_drops_matching_files",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-exclude-slug.yml",
            ),
            rule(
                "include_outside_findings_reports_nothing",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-include-app.yml",
            ),
            rule(
                "include_and_exclude",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-include-exclude.yml",
            ),
            rule(
                "project_exclude",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-project-exclude.yml",
            ),
            rule(
                "project_entry_beside_repository_entry",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-project-target.yml",
            ),
            rule(
                "comment_in_excluded_file",
                "production-dependency-declarations/filtered-suppression",
                "exclude-slug.yml",
            ),
            rule(
                "two_independent_entries",
                "production-dependency-declarations/include-exclude-filtering",
                "../configs/workspace-packages-two-includes.yml",
            ),
        ],
    );
}

#[test]
fn production_dependency_declarations_resolution_json_matches_snapshot() {
    assert_saved_fixture(
        "production_dependency_declarations_resolution",
        &[
            production("emitted_extensions", "emitted-extensions"),
            production("emitted_extensions_declared", "emitted-extensions-declared"),
            production("tsconfig_paths", "tsconfig-paths"),
            production("tsconfig_paths_declared", "tsconfig-paths-declared"),
            rule(
                "tsconfig_paths_outside_workspace_roots",
                "production-dependency-declarations/tsconfig-paths",
                "without-tokens.yml",
            ),
        ],
    );
}

#[test]
fn dot_relative_test_globs() {
    super::super::check_json_snapshot::assert_saved_fixture_checked(
        "dot_relative_test_globs",
        &[rule(
            "test_helper",
            "production-dependency-declarations/test-pattern-reachable-file-is-excluded",
            "../configs/dot-test-globs.yml",
        )],
        &[],
        true,
        &[],
        &mut |_| {},
    );
}
