use super::{report, selected_files};
use serde_json::json;

const ALL_FOUR: &[&str] = &[
    "src/Banner.stories.tsx",
    "src/Button.stories.tsx",
    "src/Card.stories.tsx",
    "src/Panel.stories.tsx",
];

fn assert_stories(name: &str, changed: &str, expected: &[&str]) {
    let result = report(name, changed, false);
    assert_eq!(result["warnings"], json!([]), "{name} {changed}: {result}");
    assert_eq!(
        result["fallback_triggered"], false,
        "{name} {changed}: {result}"
    );
    assert_eq!(
        selected_files(&result),
        expected,
        "{name} {changed}: {result}"
    );
}

#[test]
fn shared_helper_keeps_resource_edge_for_project_that_did_not_read_it() {
    let name = "vitest-storybook-alias-shared-helper";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn shared_replacement_const_keeps_resource_edge_for_unread_and_non_alias_uses() {
    let name = "vitest-storybook-alias-shared-const";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "mocks/banner-stub.tsx", ALL_FOUR);
}

#[test]
fn unwalked_importer_alias_keeps_resource_edge() {
    let name = "vitest-storybook-alias-unwalked-importer";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn partial_map_with_dynamic_element_keeps_resource_edge() {
    let name = "vitest-storybook-alias-partial-map";
    assert_stories(name, "mocks/card-stub.tsx", ALL_FOUR);
    assert_stories(name, "src/components/CardDetail.tsx", ALL_FOUR);
}

#[test]
fn grouped_unanchored_regex_preserves_suffix_and_narrows() {
    let name = "vitest-storybook-alias-grouped-regex";
    assert_stories(name, "mocks/components/Card.tsx", &["src/Card.stories.tsx"]);
    assert_stories(
        name,
        "src/components/CardDetail.tsx",
        &["src/Card.stories.tsx"],
    );
}

#[test]
fn reassigned_let_and_non_vite_bindings_keep_resource_edges() {
    let name = "vitest-storybook-alias-binding-checks";
    assert_stories(
        name,
        "mocks/card-stub.tsx",
        &["src/Button.stories.tsx", "src/Card.stories.tsx"],
    );
    assert_stories(
        name,
        "mocks/banner-stub.tsx",
        &["src/Banner.stories.tsx", "src/Button.stories.tsx"],
    );
    assert_stories(
        name,
        "mocks/panel-stub.tsx",
        &["src/Button.stories.tsx", "src/Panel.stories.tsx"],
    );
}

#[test]
fn declared_exported_vite_final_tracks_config_param_and_narrows() {
    assert_stories(
        "vitest-storybook-alias-declared-fn",
        "mocks/card-stub.tsx",
        &["src/Card.stories.tsx"],
    );
}

const SHARED_STORIES: &[&str] = &[
    "src/Direct.stories.tsx",
    "src/Indirect.stories.tsx",
    "src/Other.stories.tsx",
];

#[test]
fn alias_coverage_requires_each_inline_url_to_have_an_importer() {
    assert_stories(
        "vitest-storybook-alias-shared-urls",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_includes_plain_path_replacements() {
    assert_stories(
        "vitest-storybook-alias-shared-path",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_does_not_credit_a_workspace_condition() {
    assert_stories(
        "vitest-storybook-alias-workspace-override",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_keeps_package_imports_hidden_inside_dependencies() {
    assert_stories(
        "vitest-storybook-alias-package-consumer",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_distinguishes_unread_urls_on_the_same_line() {
    assert_stories(
        "vitest-storybook-alias-shared-line",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_map_parameter_shadows_outer_find_and_both_entries_narrow() {
    assert_stories(
        "vitest-storybook-alias-map-shadow",
        "mocks/stub.js",
        &SHARED_STORIES[..2],
    );
}

#[test]
fn alias_coverage_keeps_an_ambiguous_relative_replacement() {
    assert_stories(
        "vitest-storybook-alias-relative-path",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_resolves_extensionless_package_target_before_comparing() {
    assert_stories(
        "vitest-storybook-alias-extensionless-stub",
        "mocks/stub.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_resolves_directory_index_target_before_comparing() {
    assert_stories(
        "vitest-storybook-alias-index-stub",
        "mocks/stub/index.js",
        SHARED_STORIES,
    );
}

#[test]
fn alias_coverage_narrows_when_extensionless_alias_has_importer() {
    assert_stories(
        "vitest-storybook-alias-extensionless-covered",
        "mocks/stub.js",
        &SHARED_STORIES[..2],
    );
}

#[test]
fn local_shadowing_keeps_resource_edge_instead_of_reading_outer_bindings() {
    let expected = &["src/Direct.stories.tsx", "src/Other.stories.tsx"];
    for stub in [
        "mocks/let-stub.js",
        "mocks/var-stub.js",
        "mocks/const-fn-stub.js",
        "mocks/local-fn-stub.js",
        "mocks/param-stub.js",
        "mocks/merge-param-stub.js",
        "mocks/import-shadow-stub.js",
    ] {
        assert_stories("vitest-storybook-alias-local-shadow", stub, expected);
    }
    assert_stories(
        "vitest-storybook-alias-local-shadow",
        "mocks/helper-param-stub.js",
        &["src/Other.stories.tsx"],
    );
    let shadowed_url = report(
        "vitest-storybook-alias-local-shadow",
        "mocks/target-shadow-stub.js",
        false,
    );
    assert_eq!(shadowed_url["warnings"], json!([]), "{shadowed_url}");
    assert_eq!(selected_files(&shadowed_url), Vec::<&str>::new());
    assert_eq!(
        shadowed_url["unaccounted_changed_files"],
        json!(["mocks/target-shadow-stub.js"])
    );
}

#[test]
fn map_callback_parameter_does_not_leak_into_outer_helpers() {
    for stub in ["mocks/fn-stub.js", "mocks/arrow-stub.js"] {
        assert_stories(
            "vitest-storybook-alias-map-helper-leak",
            stub,
            &["src/Other.stories.tsx"],
        );
    }
}

#[test]
fn top_scope_imports_and_lists_are_not_hidden_by_vite_final_locals() {
    let expected = &["src/Direct.stories.tsx", "src/Indirect.stories.tsx"];
    for stub in [
        "mocks/alias-stub.js",
        "mocks/spread-stub.js",
        "mocks/merge-stub.js",
        "mocks/map-list-stub.js",
    ] {
        assert_stories("vitest-storybook-alias-top-scope-import", stub, expected);
    }
}

#[test]
fn closure_helpers_resolve_captured_aliases_in_defining_scope() {
    for stub in [
        "mocks/array-stub.js",
        "mocks/nested-fn-stub.js",
        "mocks/const-chain-stub.js",
    ] {
        assert_stories(
            "vitest-storybook-alias-closure-scope",
            stub,
            &["src/Direct.stories.tsx"],
        );
    }
}

#[test]
fn parameterized_and_unreadable_aliases_preserve_shared_stub_coverage() {
    for stub in ["mocks/literal-arg-stub.js", "mocks/imported-arg-stub.js"] {
        assert_stories(
            "vitest-storybook-alias-param-shared-stub",
            stub,
            &["src/Direct.stories.tsx", "src/Indirect.stories.tsx"],
        );
    }
    for stub in [
        "mocks/dynamic-arg-stub.js",
        "mocks/regex-flags-stub.js",
        "mocks/computed-key-stub.js",
        "mocks/partial-map-stub.js",
    ] {
        assert_stories(
            "vitest-storybook-alias-param-shared-stub",
            stub,
            SHARED_STORIES,
        );
    }
}

const SCOPE_RECALL: &str = "vitest-storybook-alias-scope-recall";

#[test]
fn alias_scope_recall_after_unrelated_spreads() {
    for stub in ["mocks/resolve.js", "mocks/alias.js", "mocks/wrapped.js"] {
        assert_stories(SCOPE_RECALL, stub, &["src/Direct.stories.tsx"]);
    }
    assert_stories(SCOPE_RECALL, "mocks/override.js", &[]);
}

#[test]
fn alias_scope_recall_local_module_directory() {
    for stub in ["mocks/dirname.js", "mocks/filename.js", "mocks/meta.js"] {
        assert_stories(SCOPE_RECALL, stub, &["src/Direct.stories.tsx"]);
    }
    assert_stories(SCOPE_RECALL, "mocks/foreign.js", &[]);
}

#[test]
fn alias_scope_recall_uses_implementation_after_overload() {
    assert_stories(SCOPE_RECALL, "mocks/overload.js", &["src/Direct.stories.tsx"]);
}
