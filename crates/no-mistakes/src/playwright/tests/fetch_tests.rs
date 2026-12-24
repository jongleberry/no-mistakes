use crate::playwright::analysis::fetch::collect_fetches_for_routes_from_snapshot;
use crate::playwright::test_support::fixture_path;
use crate::routes::Route;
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
    ) -> Option<Result<crate::fetch::file_facts::ParsedFileFacts, String>> {
        Some(Err(self.error.clone()))
    }
}

#[test]
fn collect_fetches_for_routes_surfaces_route_parse_errors() {
    let root = fixture_path(&["ast-snippets", "main", "invalid-route-fetch"]);
    let frontend_root = root.join("web/app");
    let routes = vec![Route {
        file: frontend_root.join("page.tsx"),
        pattern: "/".to_string(),
    }];

    let snapshot = crate::playwright::fsutil::VisiblePathSnapshot::new(&root);
    let err = collect_fetches_for_routes_from_snapshot(&routes, &frontend_root, &root, &snapshot)
        .unwrap_err();

    assert!(format!("{err:#}").contains("page.tsx"));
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
fn collect_fetches_with_facts_surfaces_prepared_fetch_errors() {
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

    let error =
        crate::playwright::analysis::fetch::collect_fetches_for_routes_from_snapshot_with_facts(
            &routes,
            &frontend_root,
            &root,
            &snapshot,
            &facts,
            None,
        )
        .expect_err("prepared fetch fact errors must surface");
    assert!(
        error.to_string().contains("child source unreadable"),
        "{error}"
    );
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
