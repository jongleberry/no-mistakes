use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "vite-optimize-deps-nested-imports";

fn case(label: &'static str, scenario: &'static str) -> (&'static str, PathBuf, PathBuf) {
    (
        label,
        rules_path(RULE, "fixture", scenario),
        rules_path(RULE, "fixture", scenario).join(".no-mistakes.yml"),
    )
}

#[test]
fn vite_optimize_deps_nested_imports_json_matches_snapshot() {
    let cases = vec![
        case("reported", "reported"),
        case("covered", "covered"),
        case("development_only", "development-only"),
        case("import_alias", "import-alias"),
        case("import_alias_covered", "import-alias-covered"),
        case("import_alias_local_gap", "import-alias-local-gap"),
        case(
            "import_alias_include_closure",
            "import-alias-include-closure",
        ),
        case(
            "import_alias_conditional_browser",
            "import-alias-conditional-browser",
        ),
        case(
            "import_alias_conditional_order",
            "import-alias-conditional-order",
        ),
        case(
            "import_alias_conditional_types",
            "import-alias-conditional-types",
        ),
        case("import_alias_package_dev", "import-alias-package-dev"),
        case(
            "import_alias_package_uncovered",
            "import-alias-package-uncovered",
        ),
        case("import_alias_undefined", "import-alias-undefined"),
        case("import_alias_unresolvable", "import-alias-unresolvable"),
        case("import_alias_non_script", "import-alias-non-script"),
        case(
            "import_alias_non_script_missing",
            "import-alias-non-script-missing",
        ),
        case("import_alias_suppression", "import-alias-suppression"),
        case("builtins", "builtins"),
        case("unanalyzable_configs", "unanalyzable-configs"),
        case("manifest_gaps", "manifest-gaps"),
        case("missing_config", "missing-config"),
        case("empty_configs", "empty-configs"),
        case("empty_packages", "empty-packages"),
        case("omitted_both", "omitted-both"),
        case("omitted_configs", "omitted-configs"),
        case("omitted_packages", "omitted-packages"),
        case("config_edges", "config-edges"),
        case("manifest_edges", "manifest-edges"),
        case("barrel_entries", "barrel-entries"),
        case("include_sources", "include-sources"),
        case("include_source_gap", "include-source-gap"),
        case("partial_includes", "partial-includes"),
        case("spread_after_include", "spread-after-include"),
        case("spread_after_root", "spread-after-root"),
        case("reexport_binding", "reexport-binding"),
        case("workspace_children", "workspace-children"),
        case("bundled_siblings", "bundled-siblings"),
        case("ignored_packages", "ignored-packages"),
        case("bundle_flags", "bundle-flags"),
        case("declared_builtins", "declared-builtins"),
        case("asset_imports", "asset-imports"),
        case("suppression", "suppression"),
        case("nested_conditions", "nested-conditions"),
        case("duplicate_names", "duplicate-names"),
        case("include_chains", "include-chains"),
        case("top_level_conditions", "top-level-conditions"),
        case("exported_styles", "exported-styles"),
        case("const_includes", "const-includes"),
        case("specifier_subpaths", "specifier-subpaths"),
        case("extensionless_main", "extensionless-main"),
        case("extensionless_main_clean", "extensionless-main-clean"),
    ];
    assert_saved_fixture("vite_optimize_deps_nested_imports", &cases);
}
