use super::parse_program_with_resolver;
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::runner_config::{prepare, take_unresolved_vitest_projects};
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};

pub(in crate::integration_tests) fn parse_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    root: &Path,
    tsconfig: &TsConfig,
    visible_files: Option<&crate::fx::PathSet>,
) -> Result<Vec<ConfigProject>> {
    let resolver = match visible_files {
        Some(visible) => ImportResolver::new(tsconfig).with_visible(visible),
        None => ImportResolver::new(tsconfig),
    };
    parse_program_with_resolver(program, source, path, config_dir, root, &resolver)
}

mod concurrency;

fn fixture_dir(sub: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/vitest-initializer-mutation")
            .join(sub),
    )
}

fn parse_with_unresolved(dir: &Path, filename: &str) -> (Vec<ConfigProject>, Vec<(PathBuf, u32)>) {
    let path = dir.join(filename);
    let source = std::fs::read_to_string(&path).unwrap();
    let visible = vec![
        path.clone(),
        dir.join("mutating-helper.mts"),
        dir.join("cjs-named-projects-helper.mjs"),
        dir.join("cjs-nested-require-helper.mjs"),
        dir.join("cjs-exclusion-factories.mjs"),
        dir.join("cjs-legacy.config.mts"),
        dir.join("vitest-shadowed-import-patterns.ts"),
        dir.join("vitest-nested-cjs-presets.cjs"),
        dir.join("getter-presets.mts"),
        dir.join("setup.mts"),
        dir.join("member-presets.mts"),
        dir.join("member-reexport.mts"),
        dir.join("member-barrel.mts"),
    ];
    let runner_configs = prepare(
        dir,
        &NoMistakesConfig::default(),
        &visible,
        &TsConfig::default(),
    );
    let (result, _) = runner_configs.with_request_cache(None, || {
        let projects = crate::integration_tests::test_support::parse_vitest(
            &source,
            &path,
            dir,
            dir,
            &TsConfig::default(),
        )
        .unwrap();
        let unresolved = take_unresolved_vitest_projects();
        (projects, unresolved)
    });
    result
}

#[test]
fn static_vitest_factory_controls_stay_complete() {
    for (dir, file, expected_names) in [
        ("static-spread", "vitest.config.mts", vec!["plain", "mocks"]),
        (
            "siblings",
            "static-plain-copy.config.mts",
            vec!["plain", "mocks"],
        ),
        ("siblings", "static-empty-override.config.mts", vec![]),
        (
            "siblings",
            "static-method-object-read.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "static-unrelated-getter-read.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "static-setter-object-read.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "static-other-class-accessor.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "static-shadowed-same-name.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "static-return-method-spread.config.mts",
            vec!["plain"],
        ),
    ] {
        let root = fixture_dir(dir);
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert!(unresolved.is_empty(), "{dir}/{file}: {unresolved:?}");
        let names: Vec<_> = projects
            .iter()
            .filter_map(|p| p.policy_name.as_deref())
            .collect();
        assert_eq!(names, expected_names, "{dir}/{file}");
    }
}

#[test]
fn mutating_vitest_factory_siblings_report_unresolved_projects() {
    let cases = [
        ("fixture", "vitest.config.mts", vec!["plain"]),
        ("workspace", "vitest.workspace.mts", vec!["plain"]),
        ("siblings", "mutating-arrow.config.mts", vec!["plain"]),
        ("siblings", "mutating-fn-expr.config.mts", vec!["plain"]),
        ("siblings", "mutating-branch.config.mts", vec!["plain"]),
        ("siblings", "mutating-empty-push.config.mts", vec![]),
        ("siblings", "mutating-root-spread.config.mts", vec!["plain"]),
        (
            "siblings",
            "mutating-root-spread-absent.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-test-factory.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-project-factory.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-project-conditional.config.mts",
            vec![],
        ),
        (
            "siblings",
            "mutating-root-object-factory.config.mts",
            vec![],
        ),
        ("siblings", "mutating-imported.config.mts", vec!["plain"]),
        (
            "siblings",
            "mutating-getter-spread.config.mts",
            vec!["plain"],
        ),
        ("siblings", "mutating-getter-read.config.mts", vec!["plain"]),
        (
            "siblings",
            "mutating-opaque-spread.config.mts",
            vec!["plain"],
        ),
        ("siblings", "mutating-shadow-let.config.mts", vec!["plain"]),
        ("siblings", "mutating-destructure.config.mts", vec!["plain"]),
        (
            "siblings",
            "mutating-spread-shift.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-imported-member.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-local-getter-read.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-method-computed.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-getter-with-setter.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-shadowed-getter.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-class-accessor.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-return-getter-spread.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-return-test-getter-spread.config.mts",
            vec!["plain"],
        ),
        (
            "siblings",
            "mutating-return-project-getter-spread.config.mts",
            vec!["plain"],
        ),
    ];
    for (dir, file, expected_names) in cases {
        let root = fixture_dir(dir);
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert_eq!(
            unresolved.len(),
            1,
            "{dir}/{file} should record unresolved projects"
        );
        let names: Vec<_> = projects
            .iter()
            .filter_map(|p| p.policy_name.as_deref())
            .collect();
        assert_eq!(names, expected_names, "{dir}/{file}");
    }
    let root = fixture_dir("siblings");
    let (root_projects, unresolved) =
        parse_with_unresolved(&root, "mutating-root-object-factory.config.mts");
    assert_eq!(unresolved.len(), 1);
    assert_eq!(root_projects.len(), 1);
    assert_eq!(root_projects[0].include, vec!["backend/good.test.mts"]);
}

#[test]
fn opaque_factory_returns_preserve_conservative_concurrency_and_deadlines() {
    use crate::integration_tests::types::{DeadlineUnknownReason, DeadlineValue};
    let root = fixture_dir("siblings");
    for (file, expected_reason) in [
        (
            "opaque-spread-factory.config.mts",
            DeadlineUnknownReason::OpaqueSpread,
        ),
        (
            "opaque-project-spread-factory.config.mts",
            DeadlineUnknownReason::OpaqueSpread,
        ),
        (
            "opaque-test-factory.config.mts",
            DeadlineUnknownReason::OpaqueTestObject,
        ),
        (
            "opaque-project-test-factory.config.mts",
            DeadlineUnknownReason::OpaqueTestObject,
        ),
    ] {
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert_eq!(unresolved.len(), 1, "{file} should record unresolved");
        assert_eq!(projects.len(), 1, "{file} should keep project");
        assert!(
            projects[0].vitest_concurrent,
            "{file} must preserve conservative concurrency"
        );
        assert!(
            matches!(
                projects[0]
                    .declared_deadlines
                    .case
                    .as_ref()
                    .map(|d| &d.value),
                Some(DeadlineValue::Unknown(reason)) if *reason == expected_reason
            ),
            "{file}: {:?}",
            projects[0].declared_deadlines.case
        );
    }
}

#[test]
fn conditional_spread_omits_key_rejects_reassigned_bindings() {
    let root = fixture_dir("siblings");
    let (projects, _) = parse_with_unresolved(&root, "conditional-spread-reassigned.config.mts");
    assert_eq!(projects.len(), 1);
    assert_ne!(projects[0].policy_name.as_deref(), Some("local"));
    assert_ne!(projects[0].include, vec!["backend/good.test.mts"]);
}

#[test]
fn vitest_commonjs_named_require_factory_call_resolves_projects() {
    let dir = fixture_dir("siblings");
    let (projects, unresolved) = parse_with_unresolved(&dir, "cjs-named-require-call.config.cjs");
    assert!(unresolved.is_empty(), "{unresolved:?}");
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].policy_name.as_deref(), Some("unit"));
    assert_eq!(projects[0].include, vec!["unit/**/*.test.ts"]);

    let (_, reassigned_unresolved) =
        parse_with_unresolved(&dir, "cjs-reassigned-factory.config.cjs");
    assert_eq!(reassigned_unresolved.len(), 1);

    let (nested_projects, nested_unresolved) =
        parse_with_unresolved(&dir, "cjs-nested-require-call.config.cjs");
    assert_eq!(nested_unresolved.len(), 1);
    assert!(nested_projects
        .iter()
        .all(|p| p.policy_name.as_deref() != Some("unit")));

    let (excl_projects, excl_unresolved) =
        parse_with_unresolved(&dir, "cjs-named-require-exclusions.config.cjs");
    assert!(excl_unresolved.is_empty(), "{excl_unresolved:?}");
    assert_eq!(excl_projects.len(), 1);
    assert_eq!(excl_projects[0].policy_name.as_deref(), Some("kept"));
}

#[test]
fn vitest_factory_initializer_flags_implicit_coercion_and_keeps_primitive_control() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-implicit-coercion/fixture"),
    );
    let (_, static_unresolved) = parse_with_unresolved(&root, "vitest-static.config.ts");
    assert!(static_unresolved.is_empty(), "{static_unresolved:?}");

    let (_, coercion_unresolved) = parse_with_unresolved(&root, "vitest-coercion.config.ts");
    assert_eq!(coercion_unresolved.len(), 1);

    let (_, outer_shadow_unresolved) =
        parse_with_unresolved(&root, "vitest-outer-process-shadow.config.ts");
    assert_eq!(outer_shadow_unresolved.len(), 1);

    let (_, nested_caller_unresolved) =
        parse_with_unresolved(&root, "vitest-nested-caller-local-getter.config.ts");
    assert_eq!(nested_caller_unresolved.len(), 1);

    let (_, nested_local_closure_unresolved) =
        parse_with_unresolved(&root, "vitest-nested-local-closure-shadow.config.ts");
    assert_eq!(nested_local_closure_unresolved.len(), 1);

    let (_, guarded_cycle_unresolved) =
        parse_with_unresolved(&root, "vitest-guarded-call-cycle.config.ts");
    assert_eq!(guarded_cycle_unresolved.len(), 1);

    let (shadowed_import_projects, shadowed_import_unresolved) =
        parse_with_unresolved(&root, "vitest-shadowed-import-helper.config.ts");
    assert!(
        shadowed_import_unresolved.is_empty(),
        "{shadowed_import_unresolved:?}"
    );
    assert_eq!(
        shadowed_import_projects[0].include,
        vec!["backend/good.test.mts"]
    );

    let (nested_literal_projects, nested_literal_unresolved) =
        parse_with_unresolved(&root, "vitest-nested-static-literal-closure.config.ts");
    assert!(
        nested_literal_unresolved.is_empty(),
        "{nested_literal_unresolved:?}"
    );
    assert_eq!(
        nested_literal_projects[0].include,
        vec!["backend/unit.test.mts"]
    );

    let (same_name_projects, same_name_unresolved) =
        parse_with_unresolved(&root, "vitest-same-name-factory-bindings.config.ts");
    assert!(same_name_unresolved.is_empty(), "{same_name_unresolved:?}");
    assert_eq!(same_name_projects.len(), 2);
    assert_eq!(same_name_projects[0].policy_name.as_deref(), Some("smoke"));
    assert_eq!(
        same_name_projects[0].include,
        vec!["backend/smoke.test.mts"]
    );
    assert_eq!(same_name_projects[1].policy_name.as_deref(), Some("unit"));
    assert_eq!(same_name_projects[1].include, vec!["backend/unit.test.mts"]);

    let (member_projects, member_unresolved) =
        parse_with_unresolved(&root, "vitest-same-name-factory-member.config.ts");
    assert!(member_unresolved.is_empty(), "{member_unresolved:?}");
    assert_eq!(member_projects.len(), 3);
    assert_eq!(member_projects[0].include, vec!["backend/smoke.test.mts"]);
    assert_eq!(member_projects[1].include, vec!["backend/good.test.mts"]);
    assert_eq!(member_projects[2].include, vec!["backend/unit.test.mts"]);

    let (nested_cjs_projects, nested_cjs_unresolved) =
        parse_with_unresolved(&root, "vitest-nested-cjs-preset.config.cjs");
    assert_eq!(nested_cjs_unresolved.len(), 1);
    assert!(nested_cjs_projects
        .iter()
        .all(|p| p.policy_name.as_deref() != Some("smoke")));
}

#[test]
fn reassigned_receivers_and_imported_getter_spreads_report_unresolved() {
    let root = fixture_dir("siblings");
    for file in [
        "projects-call-with-args.config.mts",
        "opaque-call-replacement.config.mts",
        "missing-spread-options.config.mts",
    ] {
        assert!(!parse_with_unresolved(&root, file).1.is_empty(), "{file}");
    }
    for file in [
        "mutating-reassigned-receiver.config.mts",
        "mutating-imported-root-getter-spread.config.mts",
        "mutating-imported-project-getter-spread.config.mts",
    ] {
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert_eq!(unresolved.len(), 1, "{file}");
        // An unread part next to the read project is only a possible one.
        assert!(projects[1..].iter().all(|p| p.proven_include().is_empty()));
        assert_eq!(projects[0].policy_name.as_deref(), Some("plain"), "{file}");
    }
    for file in [
        "static-local-member-root.config.mts",
        "static-imported-member-root.config.mts",
        "static-namespace-member-root.config.mts",
        "static-spread-import-member.config.mts",
        "static-bound-arrow-spread.config.mts",
        "static-empty-body-fn-spread.config.mts",
        "static-imported-fn-spread.config.mts",
        "static-spread-member-options.config.mts",
        "static-spread-call-options.config.mts",
        "reexport-unit-options.config.mts",
        "reexport-root.config.mts",
        "barrel-root.config.mts",
        "static-imported-root-method-spread.config.mts",
        "static-imported-project-method-spread.config.mts",
    ] {
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert!(unresolved.is_empty(), "{file}: {unresolved:?}");
        assert_eq!(projects.len(), 1, "{file}");
        assert_eq!(projects[0].policy_name.as_deref(), Some("plain"), "{file}");
    }
}

#[test]
fn conditional_overrides_empty_projects_and_opaque_replacements_stay_precise() {
    use crate::integration_tests::types::{DeadlineUnknownReason, DeadlineValue};
    let root = fixture_dir("siblings");
    let (cond_projects, cond_unresolved) =
        parse_with_unresolved(&root, "mutating-conditional-projects-spread.config.mts");
    assert_eq!(cond_unresolved.len(), 1);
    assert_eq!(cond_projects.len(), 2);
    assert!(cond_projects[1].proven_include().is_empty());
    assert_eq!(cond_projects[0].policy_name.as_deref(), Some("plain"));
    let (empty_projects, empty_unresolved) = parse_with_unresolved(
        &root,
        "mutating-explicit-empty-projects-restrictive-root.config.mts",
    );
    assert_eq!(empty_unresolved.len(), 1);
    assert_eq!(empty_projects.len(), 1);
    assert_eq!(empty_projects[0].unproven_include, super::default_include());
    let (replaced, replaced_unresolved) =
        parse_with_unresolved(&root, "opaque-replace-test-clears-base.config.mts");
    assert_eq!(replaced_unresolved.len(), 1);
    assert_eq!(replaced.len(), 1);
    assert!(replaced[0].policy_name.is_none());
    assert_ne!(replaced[0].include, vec!["unit/**/*.test.mts"]);
    assert!(replaced[0].vitest_concurrent);
    assert!(matches!(
        replaced[0]
            .declared_deadlines
            .case
            .as_ref()
            .map(|d| &d.value),
        Some(DeadlineValue::Unknown(
            DeadlineUnknownReason::OpaqueTestObject
        ))
    ));
    let (nested, _) = parse_with_unresolved(
        &root,
        "opaque-nested-test-preserves-outer-extends.config.mts",
    );
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].policy_name.as_deref(), Some("unit"));
    assert_eq!(nested[0].vitest_setup.len(), 1);
    assert_eq!(
        nested[0].vitest_setup[0]
            .resolved_path
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str()),
        Some("setup.mts")
    );
}
