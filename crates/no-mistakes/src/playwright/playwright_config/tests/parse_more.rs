use crate::playwright::playwright_config::parse::parse;
use crate::playwright::test_support::fixture_source;
use std::path::Path;

#[test]
fn unresolved_projects_explain_which_setting_to_change() {
    let mut messages = Vec::new();
    for (file, advice) in [
        ("obscured-dir.ts", "Set a literal testDir"),
        ("obscured-empty.ts", "Set a literal testDir"),
        ("written-root.ts", "remove later writes"),
        ("mutation-other-call.ts", "A call may mutate"),
        ("spread-mutated-projects-call.ts", "A call may mutate"),
        ("spread-mutated-projects-write.ts", "remove later writes"),
        ("spread-shared-projects-call.ts", "A call may mutate"),
        (
            "mutation-merged-literal.ts",
            "Combine them into one config object",
        ),
        (
            "mutation-merged-wrapper.ts",
            "Combine them into one config object",
        ),
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", file]);
        let error = parse(&source, Path::new("/repo")).err().expect(file);
        assert!(error.to_string().contains(advice), "{file}: {error}");
        assert!(
            !error.to_string().contains("inline array"),
            "{file}: {error}"
        );
        messages.push(format!("{file} — {error}"));
    }
    insta::assert_snapshot!("project_selection_advice", messages.join("\n"));
}

#[test]
fn resolves_identifier_backed_use_object() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "use-identifier.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./use-identifier-tests");
    assert_eq!(
        parsed.projects[0].base_url.as_deref(),
        Some("http://localhost:6200")
    );
    assert_eq!(
        parsed.projects[0].test_id_attribute.as_deref(),
        Some("data-shared")
    );
}

#[test]
fn cyclic_identifier_configs_fall_back_without_recursing() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "cyclic-config.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");
}

#[test]
fn template_literals_use_cooked_text() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "cooked-template.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, r#"tests\e2e"#);
    assert_eq!(parsed.projects[0].test_match, vec![r#"**\/*.spec.ts"#]);
}

#[test]
fn parser_handles_advanced_export_shapes() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "advanced-export-shapes.ts",
    ]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./advanced-export-tests");
    assert_eq!(
        parsed.projects[0].test_match,
        vec!["**/*.advanced-export.ts"]
    );

    let source = fixture_source(&["ast-snippets", "playwright_config", "non-object-binding.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");
}

#[test]
fn ignores_non_literal_optional_playwright_values() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "nonliteral-optional-values.ts",
    ]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./tests");
    assert_eq!(parsed.projects[0].base_url, None);
    // A non-literal `testIdAttribute` cannot be read statically, so it is left
    // `None` (deferring to the configured `selectors.testIds` fallback) rather
    // than collapsing to the `data-testid` default at parse time.
    assert_eq!(parsed.projects[0].test_id_attribute, None);
}

#[test]
fn parse_accepts_spaced_property_and_escaped_string() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "spaced-property.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, r#"tests\e2e"#);
}

#[test]
fn unwraps_nested_wrapper_call_config_object() {
    // `defineConfig(createPlaywrightConfig({ ... }))` — the inner literal is
    // recovered through the wrapper call. Options the helper adds internally
    // (e.g. testIdAttribute) stay unreadable, so it remains `None`.
    let source = fixture_source(&["ast-snippets", "playwright_config", "wrapper-call.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./wrapped-tests");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.wrapped.ts"]);
    assert_eq!(parsed.projects[0].test_id_attribute, None);
}

#[test]
fn parser_rejects_unsupported_required_values() {
    assert!(parse("export default { testDir: 123 }", Path::new("/repo")).is_err());
    assert!(parse(
        "export default { projects: [{ testDir: 123 }] }",
        Path::new("/repo")
    )
    .is_err());
    for source in [
        "export default { testDir: './stale', get testDir() { return './tests'; } }",
        "export default { testDir() { return './tests'; } }",
        "export default { projects: [{ name: 'getter', get testDir() { return './tests'; } }] }",
    ] {
        let error = parse(source, Path::new("/repo")).err().unwrap();
        assert!(error
            .to_string()
            .contains("unsupported method or accessor for testDir"));
    }
    let parsed = parse(
        "export default { get testDir() { return './dynamic'; }, testDir: './static' }",
        Path::new("/repo"),
    )
    .unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./static");
}

#[test]
fn playwright_spreads_validate_only_the_effective_directory() {
    let load = |file| {
        let source = fixture_source(&["ast-snippets", "playwright_config", file]);
        parse(&source, Path::new("/repo"))
    };
    assert_eq!(
        load("spread-unused-directory.ts").unwrap().projects[0].test_dir,
        "mobile"
    );
    for (file, message) in [
        (
            "spread-required-directory.ts",
            "expected string literal for testDir",
        ),
        (
            "opaque-root-accessor.ts",
            "unsupported method or accessor for testDir",
        ),
        (
            "spread-accessor-directory.ts",
            "unsupported method or accessor for testDir",
        ),
        (
            "spread-call-directory.ts",
            "cannot determine Playwright projects",
        ),
    ] {
        let error = load(file).err().expect(file).to_string();
        assert!(error.contains(message), "{file}: {error}");
    }
}

#[test]
fn root_options_ignore_project_values() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "project-values-only.ts",
    ]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./project-tests");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.project.ts"]);
}

#[test]
fn double_parenthesized_array_is_accepted() {
    let source = "export default { testMatch: ((['**/*.spec.ts'])) };";
    let parsed = parse(source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.spec.ts"]);
}

#[test]
fn parser_handles_ast_edge_shapes() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "no-default-export.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");

    let source = fixture_source(&["ast-snippets", "playwright_config", "non-object-default.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");

    let source = fixture_source(&["ast-snippets", "playwright_config", "default-function.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");

    let source = fixture_source(&["ast-snippets", "playwright_config", "edge-shapes.ts"]);
    let (parsed, failures) = super::super::parse::parse_partial(
        &source,
        Path::new("edge-shapes.ts"),
        Path::new("/repo"),
        None,
    )
    .unwrap();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].1.is::<super::super::UnresolvedProjects>());
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./project-tests");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.project.ts"]);
    assert_eq!(parsed.projects[0].test_ignore, vec!["**/skip/**"]);
    assert_eq!(parsed.projects[0].base_url, None);
    assert_eq!(parsed.projects[0].test_id_attribute, None);
}

#[test]
fn root_spreads_select_the_last_possible_project_list() {
    let load = |name| {
        let source = fixture_source(&["ast-snippets", "playwright_config", name]);
        parse(&source, Path::new("/repo"))
    };
    for file in [
        "written-retries.ts",
        "computed-restored.ts",
        "root-spread-list.ts",
        "root-spread-restored.ts",
        "root-spread-retries.ts",
    ] {
        assert_eq!(load(file).unwrap().projects[0].test_dir, "desktop");
    }
    assert_eq!(
        load("root-spread-absent.ts").unwrap().projects[0].test_dir,
        "."
    );
    for file in [
        "root-spread-opaque.ts",
        "root-spread-missing.ts",
        "root-spread-cycle.ts",
        "root-alias-cycle.ts",
    ] {
        assert!(load(file)
            .err()
            .expect(file)
            .is::<super::super::UnresolvedProjects>());
    }
}

#[test]
fn playwright_mutations_invalidate_spread_projects() {
    for file in [
        "mutation-assign.ts",
        "mutation-add.ts",
        "mutation-or.ts",
        "mutation-nullish.ts",
        "mutation-decrement.ts",
        "mutation-increment.ts",
        "mutation-delete.ts",
        "mutation-callback-destructure.ts",
        "mutation-callback-reassigned.ts",
        "mutation-merged-wrapper.ts",
        "mutation-merged-literal.ts",
        "mutation-returned-project.ts",
        "mutation-callback-escape.ts",
        "mutation-callback-write.ts",
        "mutation-callback-array.ts",
        "mutation-callback-unknown.ts",
        "mutation-unbound-wrapper.ts",
        "mutation-other-call.ts",
        "mutation-nested-alias.ts",
        "mutation-indirect-method.ts",
        "mutation-dynamic-read.ts",
        "mutation-default-import.ts",
        "mutation-unknown-array.ts",
        "mutation-import.ts",
        "mutation-local-spread.ts",
        "mutation-local-pattern.ts",
        "mutation-optional-delete.ts",
        "mutation-alias-assignment.ts",
        "mutation-computed.ts",
        "mutation-spread.ts",
        "mutation-destructure.ts",
        "mutation-rest.ts",
        "mutation-objectrest.ts",
        "mutation-call.ts",
        "mutation-member.ts",
        "mutation-spreadcall.ts",
        "mutation-method.ts",
        "mutation-alias.ts",
        "mutation-loop.ts",
        "mutation-unknown.ts",
        "mutation-nested.ts",
        "mutation-object.ts",
        "mutation-define.ts",
        "mutation-prototype.ts",
        "mutation-definition.ts",
        "mutation-constructor.ts",
        "mutation-shorthand.ts",
        "mutation-objectAlias.ts",
        "mutation-push.ts",
        "mutation-pop.ts",
        "mutation-shift.ts",
        "mutation-unshift.ts",
        "mutation-splice.ts",
        "mutation-sort.ts",
        "mutation-reverse.ts",
        "mutation-fill.ts",
        "mutation-copyWithin.ts",
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", file]);
        let error = parse(&source, Path::new("/repo")).err().expect(file);
        assert!(
            error.is::<super::super::UnresolvedProjects>(),
            "{file}: {error}"
        );
    }
}

#[test]
fn playwright_spread_overrides_do_not_widen_the_directory_or_keep_stale_projects() {
    for name in [
        "obscured-dir.ts",
        "written-spread.ts",
        "written-alias.ts",
        "helper-mutation.ts",
        "helper-forward.ts",
        "redeclared-alias.ts",
        "written-list.ts",
        "truncated-projects.ts",
        "replaced-project.ts",
        "written-object.ts",
        "rebound-spread.ts",
        "obscured-empty.ts",
        "computed-method.ts",
        "computed-override.ts",
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", name]);
        let error = parse(&source, Path::new("/repo")).err().expect(name);
        assert!(
            error.is::<super::super::UnresolvedProjects>(),
            "{name}: {error}"
        );
    }
}

#[test]
fn playwright_matcher_accessors_preserve_uncertainty() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "matcher-accessors.ts"]);
    let config = parse(&source, Path::new("/repo")).unwrap();
    let warnings = config.matcher_warnings(Path::new("/repo"));
    for key in ["testMatch", "testIgnore"] {
        assert!(
            warnings.iter().any(|message| message.contains(key)),
            "{warnings:?}"
        );
    }
}

#[test]
fn array_spread_copy_push_keeps_inline_array_advice() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "spread-element-copy-mutation.ts",
    ]);
    let error = parse(&source, Path::new("/repo"))
        .err()
        .expect("unresolved");
    assert!(
        error
            .to_string()
            .contains("Use an inline array of project objects"),
        "{error}"
    );
}

#[test]
fn trailing_overrides_point_to_static_rewrite() {
    for (variant, expected_line, expected_snippet) in [
        ("conditional-testdir", 3, "spread after projects"),
        ("computed-key", 4, "computed key after projects"),
    ] {
        let source = fixture_source(&[
            "codebase-analysis",
            "playwright-override-diagnostics",
            variant,
            "playwright.config.ts",
        ]);
        let error = parse(&source, Path::new("/repo")).err().expect(variant);
        let unresolved = error
            .downcast_ref::<super::super::UnresolvedProjects>()
            .unwrap();
        assert_eq!(unresolved.1, expected_line, "{variant}: {error}");
        assert!(
            error.to_string().contains(expected_snippet),
            "{variant}: {error}"
        );
        assert!(
            !error.to_string().contains("inline array"),
            "{variant}: {error}"
        );
    }
    let mutated = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "spread-override-mutated-binding.ts",
    ]);
    let mutated_err = parse(&mutated, Path::new("/repo"))
        .err()
        .expect("mutated spread binding");
    assert!(
        mutated_err.to_string().contains("remove later writes"),
        "{mutated_err}"
    );
}

#[test]
fn browser_recovery_preserves_proven_matchers_from_readonly_validated_spread() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = super::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = super::TsConfig::default();
    let graph = super::GraphProjects::new(&tsconfig, sources.clone());
    let path = root.join("env-base-url-readonly-matcher.config.mts");

    let config = super::load_selected(&root, &[path], None, Some(&sources), Some(&graph)).unwrap();
    assert_eq!(config.projects.len(), 1);
    assert_eq!(config.projects[0].test_match, vec!["**/*.smoke.ts"]);
    assert_eq!(config.projects[0].test_ignore, vec!["**/ignored/**"]);
    assert!(
        config.matcher_warnings(&root).is_empty(),
        "{:?}",
        config.matcher_warnings(&root)
    );
}

#[test]
fn predeclared_for_of_loop_mutation_remains_unresolved_in_graph_selection() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = super::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = super::TsConfig::default();
    let graph = super::GraphProjects::new(&tsconfig, sources.clone());

    let mutated = root.join("predeclared-loop-mutation.config.mts");
    let err = super::load_selected(&root, &[mutated], None, Some(&sources), Some(&graph))
        .err()
        .expect("mutating predeclared for-of loop must not keep stale directories");
    assert!(err.is::<super::super::UnresolvedProjects>(), "{err}");

    let readonly = root.join("predeclared-loop-readonly.config.mts");
    let parsed =
        super::load_selected(&root, &[readonly], None, Some(&sources), Some(&graph)).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./tests");
}

#[test]
fn callback_arguments_member_escape_pkg_main_await_values_and_deep_box_remain_unresolved() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = super::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "callback-arguments-mutation.config.mts",
        "local-destructured-escape.config.mts",
        "pkg-dir-mutation.config.cjs",
        "await-passthrough-mutation.config.mts",
        "object-values-mutation.config.mts",
        "deep-box-mutation.config.mts",
    ] {
        let path = root.join(file);
        let (_, failures) =
            super::super::load_partial_with_sources(&root, &path, &sources).unwrap();
        assert_eq!(failures.len(), 1, "{file}");
        assert!(
            failures[0].1.is::<super::super::UnresolvedProjects>(),
            "{file}: {}",
            failures[0].1
        );
    }
}
