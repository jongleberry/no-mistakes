use crate::playwright::analysis::fetch::collect_fetches_for_routes_from_snapshot;
use crate::playwright::test_support::fixture_path;
use crate::routes::Route;
use no_mistakes_ts_facts::unread::Unread;
use std::path::{Path, PathBuf};

struct MissingPreparedFetchFacts {
    source_files: Vec<PathBuf>,
}

impl crate::codebase::dependencies::graph::TsFactLookup for MissingPreparedFetchFacts {
    fn get_ts_facts(
        &self,
        _path: &Path,
    ) -> Option<&crate::codebase::ts_source::facts::TsFileFacts> {
        None
    }

    fn playwright_source_files(&self) -> Option<&[PathBuf]> {
        Some(&self.source_files)
    }
}

struct ErrPreparedFetchFacts {
    source_files: Vec<PathBuf>,
    error: String,
}

impl crate::codebase::dependencies::graph::TsFactLookup for ErrPreparedFetchFacts {
    fn get_ts_facts(
        &self,
        _path: &Path,
    ) -> Option<&crate::codebase::ts_source::facts::TsFileFacts> {
        None
    }

    fn playwright_source_files(&self) -> Option<&[PathBuf]> {
        Some(&self.source_files)
    }

    fn get_playwright_fetch_facts(
        &self,
        _path: &Path,
    ) -> Option<Result<crate::fetch::file_facts::ParsedFileFacts, Unread>> {
        Some(Err(Unread::source(self.error.clone())))
    }
}

#[test]
fn collect_fetches_for_routes_names_a_route_that_does_not_parse() {
    let root = fixture_path(&["ast-snippets", "main", "invalid-route-fetch"]);
    let frontend_root = root.join("web/app");
    let routes = vec![Route {
        file: frontend_root.join("page.tsx"),
        pattern: "/".to_string(),
    }];

    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(&root);
    let (_, unread) =
        collect_fetches_for_routes_from_snapshot(&routes, &frontend_root, &root, &snapshot)
            .unwrap();

    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].file, "web/app/page.tsx");
    assert_eq!(unread[0].reason, "parse-error");
}

#[test]
fn collect_fetches_with_facts_rejects_missing_prepared_source_facts() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright"),
    );
    let frontend_root = root.join("app");
    let page = frontend_root.join("page.tsx");
    let routes = vec![Route {
        file: page.clone(),
        pattern: "/".to_string(),
    }];
    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(&root);
    let facts = MissingPreparedFetchFacts {
        source_files: vec![page.clone()],
    };

    let error =
        crate::playwright::analysis::fetch::collect_fetches_for_routes_from_snapshot_with_facts(
            &routes,
            &frontend_root,
            &root,
            &snapshot,
            &facts,
            None,
        )
        .expect_err("a declared source without prepared fetch facts must fail");

    assert_eq!(
        error.to_string(),
        format!("missing prepared Playwright facts for {}", page.display())
    );
}

#[test]
fn collect_fetches_with_facts_names_a_file_whose_facts_failed() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright"),
    );
    let frontend_root = root.join("app");
    let page = frontend_root.join("page.tsx");
    let routes = vec![Route {
        file: page.clone(),
        pattern: "/".to_string(),
    }];
    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(&root);
    let facts = ErrPreparedFetchFacts {
        source_files: vec![page],
        error: "child source unreadable".to_string(),
    };

    let (_, unread) =
        crate::playwright::analysis::fetch::collect_fetches_for_routes_from_snapshot_with_facts(
            &routes,
            &frontend_root,
            &root,
            &snapshot,
            &facts,
            None,
        )
        .unwrap();
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].file, "app/page.tsx");
    assert_eq!(unread[0].message, "child source unreadable");
}

/// The route index borrows the request's file list, so it lists no files.
#[test]
fn collect_fetches_for_routes_does_not_discover_files_again() {
    let root = fixture_path(&["ast-snippets", "main", "invalid-route-fetch"]);
    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(&root);
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        collect_fetches_for_routes_from_snapshot(&[], &root, &root, &snapshot).unwrap()
    });
    let work = observer.snapshot().work;
    assert_eq!(work.get("discovery.roots").copied().unwrap_or(0), 0);
}
