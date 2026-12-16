use super::super::ast_nav::top_level_object_bindings;
use super::{filter_writes_in_file, ImportContext, Mutation};
use crate::test_support::{fixture_path, CountingSourceAccess};

#[test]
fn filter_writes_in_file_reports_mutation_for_predeclared_loop_write() {
    let root = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let sources = CountingSourceAccess::default();
    let path = root.join("predeclared-loop-mutation.config.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let invalidated = crate::ast::with_program(&path, &source, |program, _| {
        let mut bindings = top_level_object_bindings(program);
        let filter = filter_writes_in_file(
            program,
            &mut bindings,
            false,
            Some(ImportContext {
                path: &path,
                sources: Some(&sources),
            }),
        );
        assert!(!bindings.contains_key("projects"));
        filter.invalidated
    })
    .unwrap();
    assert_eq!(invalidated.get("projects"), Some(&Mutation::Call));
}

/// Counts every request for one path, including repeats a store would cache.
struct RequestCounter<'a> {
    inner: CountingSourceAccess,
    path: &'a std::path::Path,
    requests: std::sync::atomic::AtomicUsize,
}

impl RequestCounter<'_> {
    fn note(&self, path: &std::path::Path) {
        if path == self.path {
            self.requests
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

impl no_mistakes_ts_analysis::source_access::SourceAccess for RequestCounter<'_> {
    fn read_path(
        &self,
        path: &std::path::Path,
    ) -> no_mistakes_ts_analysis::source_access::SourceReadOutcome {
        self.note(path);
        self.inner.read_path(path)
    }

    fn read_source_path(
        &self,
        path: &std::path::Path,
    ) -> no_mistakes_ts_analysis::source_access::SourceReadOutcome {
        self.note(path);
        self.inner.read_source_path(path)
    }

    fn parse_json_path(
        &self,
        path: &std::path::Path,
    ) -> no_mistakes_ts_analysis::source_access::JsonParseOutcome {
        self.inner.parse_json_path(path)
    }
}

#[test]
fn repeated_calls_to_one_imported_validator_analyze_it_once() {
    let root = fixture_path(&["codebase-analysis", "playwright-import-cache"]);
    let validators = root.join("validators.mts");
    let config = root.join("repeated.config.mts");
    let sources = RequestCounter {
        inner: CountingSourceAccess::default(),
        path: &validators,
        requests: Default::default(),
    };
    let loaded = crate::playwright_config::load_configs_with_sources(
        &root,
        std::slice::from_ref(&config),
        Some(&sources),
    )
    .unwrap();
    assert_eq!(loaded[0].1.projects[0].test_dir, "./tests");
    assert_eq!(
        sources.requests.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}
