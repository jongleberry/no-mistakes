use super::*;

fn with_cached_sources<T>(
    sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    collect: impl FnOnce() -> T,
) -> T {
    super::super::REQUEST_CACHES.with(|caches| {
        caches
            .borrow_mut()
            .push(super::super::RequestCache::new(None, Some(sources)));
    });
    let result = collect();
    super::super::REQUEST_CACHES.with(|caches| {
        caches.borrow_mut().pop();
    });
    result
}

fn cache_source_fixture(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/integration-tests")
        .join(name)
        .join("fixture")
}

#[test]
fn read_request_source_without_cache_reads_and_errors() {
    let dir = cache_source_fixture("read-request-source-without-cache");
    let path = dir.join("cfg.ts");
    assert!(read_request_source(&path).unwrap().contains("export"));
    assert!(read_request_source(&dir.join("missing.ts")).is_err());
}

#[test]
fn read_request_source_with_session_surfaces_read_failures() {
    let missing = cache_source_fixture("read-request-source-without-cache").join("missing.ts");
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let error = read_request_source_with_session(&session, &missing).unwrap_err();
    assert!(error.to_string().contains("reading"));
}

#[test]
fn read_request_source_uses_the_cached_source_store() {
    let path = cache_source_fixture("read-request-source-cached-store").join("cfg.ts");
    let inventory =
        crate::codebase::ts_source::FileInventory::from_paths(std::slice::from_ref(&path));
    let sources = std::sync::Arc::new(crate::codebase::ts_source::SourceStore::new(
        std::sync::Arc::new(inventory),
    ));
    let source = with_cached_sources(sources, || read_request_source(&path)).unwrap();
    assert!(source.contains("ready"));
}

#[test]
fn read_request_source_reports_cached_store_failures() {
    let missing = std::path::PathBuf::from("/definitely-missing-runner-config.ts");
    let inventory =
        crate::codebase::ts_source::FileInventory::from_paths(std::slice::from_ref(&missing));
    let sources = std::sync::Arc::new(crate::codebase::ts_source::SourceStore::new(
        std::sync::Arc::new(inventory),
    ));
    let error = with_cached_sources(sources.clone(), || read_request_source(&missing)).unwrap_err();
    assert!(error.to_string().contains("reading"));
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let error = with_cached_sources(sources, || {
        read_request_source_with_session(&session, &missing)
    })
    .unwrap_err();
    assert!(error.to_string().contains("reading"));
}

#[test]
fn explicit_source_scopes_restore_the_parent_store_after_unwinding() {
    let path = cache_source_fixture("read-request-source-cached-store").join("cfg.ts");
    let store = || {
        Arc::new(crate::codebase::ts_source::SourceStore::new(Arc::new(
            crate::codebase::ts_source::FileInventory::from_paths(std::slice::from_ref(&path)),
        )))
    };
    let parent = store();
    let nested = store();
    with_request_sources(Arc::clone(&parent), || {
        assert!(Arc::ptr_eq(&cached_sources().unwrap(), &parent));
        let original = read_request_source(&path).unwrap();
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_request_sources(Arc::clone(&nested), || {
                assert!(Arc::ptr_eq(&cached_sources().unwrap(), &nested));
                assert_eq!(read_request_source(&path).unwrap(), original);
                panic!("unwind scoped source routing");
            });
        }));
        assert!(failure.is_err());
        assert!(Arc::ptr_eq(&cached_sources().unwrap(), &parent));
        assert_eq!(read_request_source(&path).unwrap(), original);
    });
    assert!(cached_sources().is_none());
    assert_eq!(parent.physical_read_count(), 1);
    assert_eq!(nested.physical_read_count(), 1);
}

#[test]
fn runner_config_read_errors_distinguish_denied_missing_and_invalid_inputs() {
    use crate::integration_tests::types::Framework;
    use std::io::ErrorKind;
    let path = cache_source_fixture("read-request-source-cached-store").join("cfg.ts");
    for (kind, expected) in [
        (ErrorKind::PermissionDenied, "grant read access"),
        (ErrorKind::NotFound, "does not exist"),
        (ErrorKind::InvalidData, "could not be read"),
    ] {
        let error = config_read_error(Framework::Vitest, &path, &kind.into()).to_string();
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("cfg.ts"));
        assert_eq!(
            error.contains("does not exist"),
            kind == ErrorKind::NotFound
        );
    }
}

#[test]
fn runner_config_read_errors_keep_the_same_context_across_source_scopes() {
    use crate::integration_tests::types::Framework;
    let root = cache_source_fixture("read-request-source-cached-store");
    let path = root.join("cfg.ts");
    let missing = root.join("missing.ts");
    let inventory =
        crate::codebase::ts_source::FileInventory::from_paths(&[path.clone(), missing.clone()]);
    let sources = Arc::new(crate::codebase::ts_source::SourceStore::new(Arc::new(
        inventory,
    )));
    for file in [&path, &missing] {
        let read = |store| {
            read_runner_config(Framework::Vitest, file, store).map_err(|error| error.to_string())
        };
        let direct = read(None);
        assert_eq!(read(Some(&sources)), direct);
        assert_eq!(with_cached_sources(sources.clone(), || read(None)), direct);
        if file == &missing {
            assert!(direct.unwrap_err().contains("vitest config does not exist"));
        } else {
            assert!(direct.unwrap().contains("ready"));
        }
    }
}
