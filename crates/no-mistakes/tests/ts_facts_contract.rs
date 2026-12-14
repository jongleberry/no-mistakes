use no_mistakes::ast::{request_parse_cache_len, with_request_parse_cache};
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::dependencies::extract::extract_import_facts_from_program_with_source;
use no_mistakes::codebase::ts_source::module_facts::extract_with_arguments;
use no_mistakes::diagnostics::{InvocationGuard, InvocationObserver};
use std::path::Path;
use std::sync::Arc;

#[test]
fn hooks_parse_cache_and_reexports_bridge_ts_facts_into_no_mistakes() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        repo_root.join("test-cases/codebase-analysis/mixed-type-import/fixture/importer.mts");
    let source: Arc<str> = std::fs::read_to_string(&fixture).unwrap().into();

    let observer = InvocationObserver::new(true);
    let _guard = InvocationGuard::install(observer.clone());
    let session = AnalysisSession::new(Some(observer.clone()));

    with_request_parse_cache(|| {
        let (import_specifiers, call_count) = session
            .with_program(&fixture, &source, |program, _parse_error| {
                let module_facts = extract_with_arguments(program, true);
                let import_facts =
                    extract_import_facts_from_program_with_source(program, source.as_ref());
                let specifiers: Vec<String> = import_facts
                    .imports
                    .into_iter()
                    .map(|import| import.specifier)
                    .collect();
                (
                    specifiers,
                    module_facts
                        .call_arguments
                        .expect("call arguments must be collected")
                        .len(),
                )
            })
            .unwrap();

        assert!(
            import_specifiers.iter().any(|spec| spec == "./types.mts"),
            "expected ./types.mts import in {import_specifiers:?}"
        );
        assert!(call_count > 0, "expected extracted call arguments");

        // Second parse of the same path hits the request parse cache without adding a second entry.
        session
            .with_program(&fixture, &source, |program, _parse_error| {
                assert!(!program.body.is_empty());
            })
            .unwrap();
        assert_eq!(request_parse_cache_len(), 1);
    });

    // InvocationGuard::install registers the ts-facts DiagnosticsHooks, which forward work
    // metrics into InvocationObserver; the second with_program call reuses the request parse
    // cache without reparsing.
    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.requests"), Some(&2));
    assert_eq!(work.get("parse.files"), Some(&1));
    assert_eq!(work.get("facts.call_arguments.collections"), Some(&1));
}
