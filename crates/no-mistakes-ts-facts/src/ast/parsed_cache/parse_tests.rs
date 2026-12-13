use super::*;
use std::path::PathBuf;

fn new_target_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/test-no-duplicate-bodies/review/package-mode/new-target.test.js",
    )
}

#[test]
fn oxc_new_target_diagnostic_matches_pinned_constant() {
    let path = new_target_fixture_path();
    let source = std::fs::read_to_string(&path).expect("read new-target fixture");
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(&path).expect("infer source type");
    let parsed = crate::ast::package_mode::with_top_level_return(&path, || {
        crate::ast::parse(&path, &allocator, &source, source_type)
    });

    assert!(parsed.program.source_type.is_script());
    assert!(!parsed.fatal_error);
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
    let diagnostic = &parsed.diagnostics[0];
    assert!(
        diagnostic.code.scope.is_none() && diagnostic.code.number.is_none(),
        "OXC now exposes a structured code ({:?}); match it instead of diagnostic text",
        diagnostic.code
    );
    assert_eq!(
        diagnostic.message.as_ref(),
        UNEXPECTED_NEW_TARGET_DIAGNOSTIC,
        "OXC reworded the new.target diagnostic; update UNEXPECTED_NEW_TARGET_DIAGNOSTIC"
    );
}

#[test]
fn commonjs_retry_uses_pinned_new_target_diagnostic_only_in_top_level_return_mode() {
    let path = new_target_fixture_path();
    let source: Arc<str> = std::fs::read_to_string(&path)
        .expect("read new-target fixture")
        .into();

    let retried = crate::ast::package_mode::with_top_level_return(&path, || {
        parse_program(&path, Arc::clone(&source), ParseMode::WithTopLevelReturn)
    })
    .expect("parse with top-level return");
    retried.with_dependent(|_, parsed| {
        assert!(parsed.strict_error.is_none(), "{:?}", parsed.strict_error);
        assert!(
            parsed.diagnostic_error.is_none(),
            "{:?}",
            parsed.diagnostic_error
        );
        assert!(parsed.panic_error.is_none(), "{:?}", parsed.panic_error);
        assert!(parsed.program.source_type.is_commonjs());
    });

    let standard = parse_program(&path, source, ParseMode::Standard).expect("parse standard");
    standard.with_dependent(|_, parsed| {
        let error = parsed
            .strict_error
            .as_deref()
            .expect("standard mode must not retry CommonJS new.target");
        assert!(error.contains(UNEXPECTED_NEW_TARGET_DIAGNOSTIC), "{error}");
    });
}
