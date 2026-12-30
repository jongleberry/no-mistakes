use super::{LintConfigRules, CORE_FALLBACK};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::source_store_for_files;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::Path;

#[test]
fn core_fallback_lint_config_hooks_are_safe_noops() {
    let table: &LintConfigRules = &CORE_FALLBACK;
    let root = Path::new(".");
    let rule = RuleDef::default();
    let config = NoMistakesConfig::default();
    let sources = source_store_for_files(&[]);
    let session = AnalysisSession::disabled();

    (table.forbidden_lint_validate)(&rule).unwrap();
    let opaque = crate::ast::with_program(Path::new("a.ts"), "export const x = 1;", |p, s| {
        (table.forbidden_lint_collect_opaque)(p, s)
    })
    .unwrap();
    assert!(opaque.is::<()>());
    let (non_ts, err) =
        (table.forbidden_lint_collect_non_ts_opaque)(&session, Path::new("a.py"), "", false);
    assert!(non_ts.is::<()>() && err.is_none());
    assert!((table.forbidden_lint_required_files)(root, &config, &[])
        .unwrap()
        .is_empty());
    assert!((table.forbidden_lint_attribute_paths)(root, &config, &[])
        .unwrap()
        .is_empty());
    let mut inferred = crate::codebase::config::InferredRoots::default();
    assert!(!(table.forbidden_lint_application_has_files)(
        root,
        &config,
        &rule,
        &[],
        &mut inferred
    )
    .unwrap());
    assert!((table.forbidden_lint_check_with_files)(root, &config, &[])
        .unwrap()
        .is_empty());
    assert!(
        (table.forbidden_lint_check_prepared)(root, &config, &[], &sources, None, false)
            .unwrap()
            .is_empty()
    );

    (table.lint_enforcement_validate)(&rule).unwrap();
    assert!((table.lint_enforcement_required_files)(root, &config, &[])
        .unwrap()
        .is_empty());
    assert!(
        (table.lint_enforcement_covered_files)(root, &config, &[], "no-var", None, &sources)
            .unwrap()
            .is_empty()
    );
    let mut findings = Vec::new();
    (table.lint_enforcement_coalesce)(&mut findings);
    assert!(findings.is_empty());
    assert!(
        (table.lint_enforcement_check_with_files)(root, &config, &[])
            .unwrap()
            .is_empty()
    );
    assert!(
        (table.lint_enforcement_check_prepared)(root, &config, &[], &sources, None)
            .unwrap()
            .is_empty()
    );

    (table.ast_grep_validate)(&rule).unwrap();
    assert!((table.ast_grep_check)(root, &config, &[], &sources)
        .unwrap()
        .is_empty());

    (table.no_mistakes_config_validate)(&rule).unwrap();
    assert!(
        (table.no_mistakes_config_check)(root, &config, &[], &sources)
            .unwrap()
            .is_empty()
    );
}
