use super::{check_json_case::case, check_json_snapshot::assert_saved_fixture};

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn rule(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/rules/{dir}"), config)
}

fn unique(label: &'static str, scenario: &str) -> Case {
    let dir = format!("test-cases/codebase-analysis/unique-exports-{scenario}/fixture");
    case(label, &dir, ".no-mistakes.yml")
}

#[test]
fn finite_set_consistency_utilities_json_matches_snapshot() {
    let dir = "finite-set-consistency/utilities";
    let cases = [rule("utilities", dir, ".no-mistakes.yml")];
    assert_saved_fixture("finite_set_consistency_utilities", &cases);
}

#[test]
fn coverage_producer_assertion_owner_uncertainty_json_matches_snapshot() {
    let dir = "coverage-producer-assertion-owner-uncertainty/fixture";
    assert_saved_fixture(
        "coverage_producer_assertion_owner_uncertainty",
        &[
            rule("dispatch", dir, "dispatch.yml"),
            rule("depth", dir, "depth.yml"),
            rule("nodes", dir, "nodes.yml"),
            rule("mixed", dir, "mixed.yml"),
            rule("both", dir, "both.yml"),
            rule("custom", dir, "custom.yml"),
            rule("advise", dir, "advise.yml"),
            rule("source", dir, "source.yml"),
            rule("disabled", dir, "disabled.yml"),
        ],
    );
}

#[test]
fn coverage_producer_assertion_owner_builtins_json_matches_snapshot() {
    let dir = "coverage-producer-assertion-owner-builtins/fixture";
    let names = [
        "pass",
        "no-owner",
        "callback-named",
        "callback-inline",
        "callback-storage",
        "callback-stored",
        "callback-unresolved",
        "third-party",
        "third-party-catch",
        "push-sink",
        "record-sink",
        "replace-string",
        "replace-inline",
        "replace-unresolved",
        "many",
        "globals",
        "imported-callback",
        "continuations",
        "review-parent",
        "review-parent-ignore",
        "review-storage",
        "review-storage-constructor",
        "review-storage-constructor-ignore",
        "review-context",
        "review-timer",
        "review-array",
        "review-array-ignore",
        "review-array-from",
        "review-array-from-ignore",
        "review-array-aliases",
        "review-array-aliases-ignore",
        "consumer-shapes",
        "review-generic-shapes",
        "review-generic-shapes-advise",
        "review-generic-shapes-ignore",
        "review-receiver-results",
        "json-reviver",
        "member-callback",
        "namespace-all",
        "namespace-default",
        "namespace-named",
        "namespace-export",
        "namespace-shadowed",
        "map-get",
        "array-callback",
        "namespace-nested",
        "namespace-ambiguous",
        "namespace-cycle",
        "namespace-bare",
        "namespace-value",
        "builtin-name-only",
        "external-nested",
        "disabled",
    ];
    let mut cases: Vec<Case> = names
        .iter()
        .map(|name| rule(name, dir, &format!("{name}.yml")))
        .collect();
    cases.push(rule(
        "without-storage",
        "coverage-producer-assertion-owner-builtins-no-storage/fixture",
        "check.yml",
    ));
    cases.push(rule(
        "storage-closure",
        "coverage-producer-assertion-owner-storage-closure/fixture",
        "check.yml",
    ));
    cases.push(rule(
        "storage-wrapper",
        "coverage-producer-assertion-owner-storage-wrapper/fixture",
        "check.yml",
    ));
    assert_saved_fixture("coverage_producer_assertion_owner_builtins", &cases);
}

#[test]
fn coverage_producer_assertion_owner_external_stars_json_matches_snapshot() {
    let dir = "coverage-producer-assertion-owner-external-stars/fixture";
    assert_saved_fixture(
        "coverage_producer_assertion_owner_external_stars",
        &[
            rule("enabled", dir, ".no-mistakes.yml"),
            rule("disabled", dir, "disabled.yml"),
        ],
    );
}

#[test]
fn coverage_producer_assertion_owner_json_matches_snapshot() {
    let dir = "coverage-producer-assertion-owner/fixture";
    assert_saved_fixture(
        "coverage_producer_assertion_owner",
        &[
            rule("default", dir, ".no-mistakes.yml"),
            rule("advise", dir, "advise.yml"),
            rule("ignore", dir, "ignore.yml"),
            rule("disabled", dir, "disabled.yml"),
            rule("filtered", dir, "filtered.yml"),
            rule("suppression", dir, "suppression.yml"),
            rule("mixed", dir, "mixed.yml"),
            rule("nodes", dir, "nodes.yml"),
            rule("switches", dir, "switches.yml"),
            rule("custom", dir, "custom.yml"),
            rule("applications", dir, "applications.yml"),
            rule("depth", dir, "depth.yml"),
            rule("generators", dir, "generators-report.yml"),
            rule("import_forms", dir, "import-forms-report.yml"),
            rule("parse_error", dir, "parse-error.yml"),
            rule("ambiguous_callback", dir, "ambiguous-callback.yml"),
            rule("missing_file", dir, "missing-file.yml"),
            rule("typo", dir, "typo.yml"),
        ],
    );
}

#[test]
fn coverage_producer_assertion_owner_fs_json_matches_snapshot() {
    assert_saved_fixture(
        "coverage_producer_assertion_owner_fs",
        &[rule(
            "fs_io",
            "coverage-producer-assertion-owner-fs/fixture",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn declared_payload_compatibility_json_matches_snapshot() {
    let dir = "fixtures/rules/declared-payload-compatibility";
    assert_saved_fixture(
        "declared_payload_compatibility",
        &[
            case("fail", &format!("{dir}/fail"), ".no-mistakes.yml"),
            case("pass", &format!("{dir}/pass"), ".no-mistakes.yml"),
            case("report", &format!("{dir}/effort"), "report.yml"),
            case("advise", &format!("{dir}/effort"), "advise.yml"),
            case("ignore", &format!("{dir}/effort"), "ignore.yml"),
            case("max", &format!("{dir}/effort"), "max.yml"),
        ],
    );
}

#[test]
fn doc_consistency_json_matches_snapshot() {
    let dir = "doc-consistency/fixture";
    assert_saved_fixture(
        "doc_consistency",
        &[
            rule("fail", &format!("{dir}/fail"), ".no-mistakes.yml"),
            rule("pass", &format!("{dir}/pass"), ".no-mistakes.yml"),
            rule("patterns", &format!("{dir}/patterns"), ".no-mistakes.yml"),
        ],
    );
}

#[test]
fn finite_set_consistency_readonly_and_field_suppressions() {
    assert_saved_fixture(
        "finite_set_consistency_readonly",
        &[rule(
            "selection",
            "finite-set-consistency/readonly",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn finite_set_consistency_optional_json_matches_snapshot() {
    let dir = "finite-set-consistency/optional";
    assert_saved_fixture(
        "finite_set_consistency_optional",
        &[
            rule("default", dir, "default.yml"),
            rule("optional", dir, ".no-mistakes.yml"),
            rule("matching", dir, "matching.yml"),
            rule("drift", dir, "drift.yml"),
            rule("unsupported", dir, "unsupported.yml"),
            rule("invalid", dir, "invalid.yml"),
        ],
    );
}

#[test]
fn finite_set_consistency_selection_json_matches_snapshot() {
    let dir = "finite-set-consistency/selection";
    assert_saved_fixture(
        "finite_set_consistency_selection",
        &[
            rule("matching", dir, ".no-mistakes.yml"),
            rule("extra_value", dir, "drift.yml"),
            rule("unsupported", dir, "invalid.yml"),
        ],
    );
}

#[test]
fn finite_set_consistency_properties_json_matches_snapshot() {
    let dir = "finite-set-consistency/properties";
    let cases = [rule("properties", dir, ".no-mistakes.yml")];
    assert_saved_fixture("finite_set_consistency_properties", &cases);
}

#[test]
fn finite_set_consistency_json_matches_snapshot() {
    let errors = "finite-set-consistency/advise-errors";
    assert_saved_fixture(
        "finite_set_consistency",
        &[
            rule(
                "glob_coverage",
                "finite-set-consistency/fixture",
                "../config/finite_set_consistency_glob_coverage_appears_in_cli_json.yml",
            ),
            rule(
                "suppression",
                "finite-set-consistency/suppression",
                "check.yml",
            ),
            rule("report", "finite-set-consistency/effort", "report.yml"),
            rule("advise", "finite-set-consistency/effort", "advise.yml"),
            rule("ignore", "finite-set-consistency/effort", "ignore.yml"),
            rule(
                "aborted_comparison",
                "finite-set-consistency/aborted-comparison",
                "report.yml",
            ),
            rule("missing_yaml", errors, "missing-config.yml"),
            rule("invalid_yaml", errors, "invalid-config.yml"),
        ],
    );
}

#[test]
fn lockfile_allowlist_json_matches_snapshot() {
    let dir = "lockfile-allowlist/fixture";
    assert_saved_fixture(
        "lockfile_allowlist",
        &[
            rule("fail", &format!("{dir}/fail"), ".no-mistakes.yml"),
            rule("pass", &format!("{dir}/pass"), ".no-mistakes.yml"),
            rule(
                "suppression",
                &format!("{dir}/suppression"),
                "../fail/.no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn unique_exports_json_matches_snapshot() {
    assert_saved_fixture(
        "unique_exports",
        &[
            unique("basic", "basic"),
            unique("strict", "strict"),
            unique("edge_cases", "edge-cases"),
            unique("type_value_strict", "type-value-strict"),
            unique("path_filters", "path-filters"),
            unique("config_disabled", "config-disabled"),
        ],
    );
}

fn unique_tree(label: &'static str, scenario: &str, tree: &str) -> Case {
    let dir = format!("test-cases/codebase-analysis/unique-exports-{scenario}/fixture/{tree}");
    case(label, &dir, ".no-mistakes.yml")
}

#[test]
fn unique_exports_import_barrels_json_matches_snapshot() {
    assert_saved_fixture(
        "unique_exports_import_barrels",
        &[
            unique_tree("clean", "import-barrels", "clean"),
            unique_tree("reported", "import-barrels", "reported"),
            unique_tree("scope", "import-barrels", "scope"),
        ],
    );
}

#[test]
fn unique_exports_nextjs_generators_json_matches_snapshot() {
    assert_saved_fixture(
        "unique_exports_nextjs_generators",
        &[
            unique("clean", "nextjs-generators"),
            unique("private", "private-orchard"),
        ],
    );
}

#[test]
fn unique_exports_nextjs_root_modules_json_matches_snapshot() {
    let scenario = "nextjs-root-modules";
    assert_saved_fixture(
        "unique_exports_nextjs_root_modules",
        &[
            unique_tree("clean", scenario, "clean"),
            unique_tree("hoisted", scenario, "hoisted"),
            unique_tree("reported", scenario, "reported"),
        ],
    );
}

#[test]
fn unique_exports_same_file_json_matches_snapshot() {
    assert_saved_fixture(
        "unique_exports_same_file",
        &[
            unique_tree("declarations", "same-file", "declarations"),
            unique_tree("aliases", "same-file", "two-aliases"),
            unique_tree("late-barrel", "same-file", "late-barrel"),
            unique_tree("late-barrel-mts", "same-file", "late-barrel-mts"),
            unique_tree("alias-only", "same-file", "alias-only"),
            unique_tree("barrels", "same-file", "barrels"),
            unique_tree("clean", "same-file", "reexports"),
            unique_tree("duplicate", "same-file", "reexports-duplicate"),
            unique_tree("default", "same-file", "default"),
            unique_tree("merged", "same-file", "merged"),
            unique_tree("strict", "same-file", "strict"),
        ],
    );
}

#[test]
fn unique_exports_same_file_comments_json_matches_snapshot() {
    let scenario = "same-file";
    assert_saved_fixture(
        "unique_exports_same_file_comments",
        &[
            unique_tree("needed", scenario, "comments-needed"),
            unique_tree("needed-default", scenario, "comments-needed-default"),
            unique_tree("one-missing", scenario, "comments-one-missing"),
            unique_tree("unused", scenario, "comments-unused"),
        ],
    );
}

#[test]
fn unique_exports_commonjs_json_matches_snapshot() {
    let handlers = "test-cases/codebase-analysis/unique-exports-commonjs/fixture/handlers";
    assert_saved_fixture(
        "unique_exports_commonjs",
        &[
            unique_tree("configs", "commonjs", "configs"),
            unique_tree("migrations", "commonjs", "migrations"),
            unique_tree("index_files", "commonjs", "index-files"),
            unique_tree("reported", "commonjs", "reported"),
            unique_tree("readers", "commonjs", "readers"),
            unique_tree("aliases", "commonjs", "aliases"),
            unique_tree("loaders", "commonjs", "loaders"),
            unique_tree("replaced", "commonjs", "replaced"),
            unique_tree("handlers", "commonjs", "handlers"),
            case("handlers_project", handlers, "project.yml"),
            case("handlers_with_tests", handlers, "with-tests.yml"),
        ],
    );
}

#[test]
fn coverage_producer_assertion_owner_builtins_require_runtime_class_fields() {
    use no_mistakes::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};

    let path = super::check_json_snapshot::rules_path(
        "coverage-producer-assertion-owner-builtins",
        "fixture",
        "src/review-class-fields.mts",
    );
    let facts = collect_ts_facts(
        std::slice::from_ref(&path),
        TsFactPlan {
            function_calls: true,
            value_flow: true,
            call_eligibility: true,
            ..TsFactPlan::default()
        },
    );
    let file = facts.get(&path).unwrap();
    let source = std::fs::read_to_string(&path).unwrap();
    let callback_proof = |subject: &str| {
        let call = file
            .value_flow
            .calls
            .iter()
            .find(|call| source[call.offset as usize..].starts_with(subject))
            .unwrap();
        file.builtin_callback_calls
            .get(&(call.offset, call.end))
            .copied()
    };
    assert_eq!(callback_proof("this.stable.map"), Some(Some(&[0][..])));
    assert_eq!(callback_proof("this.opaque.map"), None);
    assert_eq!(callback_proof("this.rows.map"), None);
}

#[test]
fn finite_set_generic_union_parameter_shadows_module_alias() {
    let dir = "finite-set-consistency/sources";
    assert_saved_fixture(
        "finite_set_generic_alias",
        &[
            rule("shared", dir, "fixed.yml"),
            rule("shadowed", dir, "shadowed.yml"),
        ],
    );
}

#[test]
fn finite_set_consistency_forms_json_matches_snapshot() {
    let dir = "finite-set-consistency/forms";
    assert_saved_fixture(
        "finite_set_consistency_forms",
        &[
            rule("known", dir, "known.yml"),
            rule("known_stale", dir, "known-stale.yml"),
            rule("helpers", dir, "helpers.yml"),
            rule("helpers_stale", dir, "helpers-stale.yml"),
            rule("utilities", dir, "utilities.yml"),
            rule("utilities_unknown", dir, "utilities-unknown.yml"),
            rule("helpers_unknown", dir, "helpers-unknown.yml"),
            rule("unknown", dir, "unknown.yml"),
            rule("unknown_advise", dir, "unknown-advise.yml"),
            rule("missing", dir, "missing.yml"),
        ],
    );
}

#[test]
fn forbidden_calls_global_objects_json_matches_snapshot() {
    assert_saved_fixture(
        "forbidden_calls_global_objects",
        &[rule(
            "global_objects",
            "forbidden-calls/global-objects",
            "check.yml",
        )],
    );
}

#[test]
fn finite_set_sql_labels_json_matches_snapshot() {
    let dir = "finite-set-consistency/sql-labels";
    assert_saved_fixture(
        "finite_set_sql_labels",
        &[
            rule("complete", dir, "mist.yml"),
            rule("unresolved", dir, "rain.yml"),
            rule("conflicting", dir, "wind.yml"),
            rule("identifier", dir, "snow.yml"),
        ],
    );
}
