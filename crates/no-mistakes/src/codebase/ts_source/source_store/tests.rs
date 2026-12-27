use super::SourceStore;
use crate::codebase::ts_source::FileInventory;
use proc_macro2::{Span, TokenStream};
use rayon::prelude::*;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};

const CONCURRENT_CALLERS: usize = 16;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/analysis-dataset/source-store")
        .join(path)
}

#[test]
fn successful_reads_are_exact_and_memoized_across_threads() {
    let path = fixture("alpha.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));

    let sources = (0..16)
        .into_par_iter()
        .map(|_| store.read_path(&path).unwrap())
        .collect::<Vec<_>>();

    assert_eq!(&*sources[0], "export const alpha = \"α\";\n");
    assert!(sources
        .iter()
        .all(|source| Arc::ptr_eq(source, &sources[0])));
    assert_eq!(store.physical_read_count(), 1);
    assert_eq!(
        observer.source_read_snapshot()[&crate::codebase::ts_resolver::normalize_path(&path)],
        1
    );
    let work = observer.snapshot().work;
    assert_eq!(work["source.requests"], 16);
    assert_eq!(work["source.reads"], 1);
    assert_eq!(work["source.cache_hits"], 15);
}

#[test]
fn failed_reads_are_memoized_with_the_original_io_kind() {
    let missing = fixture("missing.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&missing)));
    let id = inventory.id_for_path(&missing).unwrap();
    let store = SourceStore::new(inventory);

    let first = store.read(id).unwrap().unwrap_err();
    let second = store.read(id).unwrap().unwrap_err();

    assert_eq!(first.kind(), ErrorKind::NotFound);
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(store.physical_read_count(), 1);
}

#[test]
fn strict_utf8_read_errors_are_cached() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/shared-facts/fixture/src/unreadable.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&directory)));
    let store = SourceStore::new(inventory);

    let first = store.read_path(&directory).unwrap_err();
    let second = store.read_path(&directory).unwrap_err();

    assert!(matches!(
        first.kind(),
        ErrorKind::IsADirectory | ErrorKind::PermissionDenied
    ));
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(store.physical_read_count(), 1);
}

#[test]
fn supplemental_paths_are_memoized_without_changing_the_frozen_inventory() {
    let known = fixture("alpha.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&known)));
    let store = SourceStore::new(Arc::clone(&inventory));
    let supplemental = fixture("beta.ts");

    assert!(Arc::ptr_eq(store.inventory(), &inventory));
    let first = store.read_path(&supplemental).unwrap();
    let second = store.read_path(&supplemental).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(store.inventory().len(), 1);
    assert_eq!(store.physical_read_count(), 1);
}

#[test]
fn json_load_failures_retain_io_and_syntax_causes() {
    let missing = fixture("missing.json");
    let malformed = fixture("alpha.ts");
    let unreadable = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/shared-facts/fixture/src/unreadable.ts");
    let inventory = Arc::new(FileInventory::from_paths(&[
        missing.clone(),
        malformed.clone(),
        unreadable.clone(),
    ]));
    let store = SourceStore::new(inventory);

    let first_missing = store.parse_json_path(&missing).unwrap_err();
    let second_missing = store.parse_json_path(&missing).unwrap_err();
    let first_missing_message = first_missing.to_string();
    assert!(std::error::Error::source(&first_missing).is_some());
    let super::JsonLoadError::Io(first_io) = first_missing else {
        panic!("missing JSON must retain its filesystem error");
    };
    let super::JsonLoadError::Io(second_io) = second_missing else {
        panic!("cached missing JSON must retain its filesystem error");
    };
    assert_eq!(first_io.kind(), ErrorKind::NotFound);
    assert_eq!(first_missing_message, first_io.to_string());
    assert!(Arc::ptr_eq(&first_io, &second_io));

    let syntax = store.parse_json_path(&malformed).unwrap_err();
    let syntax_message = syntax.to_string();
    assert!(std::error::Error::source(&syntax).is_some());
    let super::JsonLoadError::Syntax(error) = syntax else {
        panic!("malformed JSON must retain its syntax error");
    };
    assert_eq!(syntax_message, error.to_string());
    assert_ne!(
        error.to_string(),
        "EOF while parsing a value at line 1 column 0"
    );

    let super::JsonLoadError::Io(error) = store.parse_json_path(&unreadable).unwrap_err() else {
        panic!("unreadable JSON must retain its filesystem error");
    };
    assert!(matches!(
        error.kind(),
        ErrorKind::IsADirectory | ErrorKind::PermissionDenied
    ));
    assert_eq!(store.physical_read_count(), 3);
    assert_eq!(store.json_parse_count(), 3);
}

#[test]
fn workspace_root_error_reports_cached_missing_manifest_io_cause() {
    let manifest = fixture("missing-root/package.json");
    let root = manifest.parent().unwrap();
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&manifest)));
    let store = SourceStore::new(inventory);

    let error = crate::codebase::workspaces::load_from_source_store(root, &store)
        .unwrap_err()
        .to_string();

    assert!(
        error.contains("failed to load workspace manifest"),
        "{error}"
    );
    assert!(error.contains("package.json"), "{error}");
    assert!(!error.contains("EOF while parsing"), "{error}");
    assert_eq!(store.physical_read_count(), 1);
}

#[test]
fn package_manifest_json_is_parsed_once_across_workspace_and_rule_consumers() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/workspace-symbol/package.json");
    let root = manifest.parent().unwrap();
    let files = vec![manifest.clone()];
    let inventory = Arc::new(FileInventory::from_paths(&files));
    let store = SourceStore::new(inventory);

    let package =
        crate::codebase::workspaces::load_root_package_from_source_store(root, &files, &store)
            .unwrap();
    assert!(package.is_some());
    let _dependencies = crate::codebase::package_deps::dependency_entries_from_source_store(
        &manifest,
        crate::codebase::package_deps::ALL_DEPENDENCY_FIELDS,
        &store,
    );

    assert_eq!(store.json_parse_count(), 1);
    assert_eq!(store.physical_read_count(), 1);
}

#[test]
fn concurrent_json_successes_have_exact_parse_and_cache_hit_metrics() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/workspace-symbol/package.json");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&manifest)));
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    let barrier = Arc::new(Barrier::new(CONCURRENT_CALLERS));

    let values = std::thread::scope(|scope| {
        let handles = (0..CONCURRENT_CALLERS)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let manifest = &manifest;
                let store = &store;
                scope.spawn(move || {
                    barrier.wait();
                    store.parse_json_path(manifest).unwrap()
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });

    assert!(values.iter().all(|value| Arc::ptr_eq(value, &values[0])));
    assert_eq!(store.json_parse_count(), 1);
    let work = observer.snapshot().work;
    assert_eq!(work["manifest.requests"], CONCURRENT_CALLERS as u64);
    assert_eq!(work["manifest.parses"], 1);
    assert_eq!(work["manifest.cache_hits"], (CONCURRENT_CALLERS - 1) as u64);
    assert_eq!(work.get("manifest.errors").copied().unwrap_or_default(), 0);
}

#[test]
fn concurrent_json_failures_have_exact_parse_and_cache_hit_metrics() {
    let malformed = fixture("alpha.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&malformed)));
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    let barrier = Arc::new(Barrier::new(CONCURRENT_CALLERS));

    let errors = std::thread::scope(|scope| {
        let handles = (0..CONCURRENT_CALLERS)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let malformed = &malformed;
                let store = &store;
                scope.spawn(move || {
                    barrier.wait();
                    store.parse_json_path(malformed).unwrap_err()
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });

    let super::JsonLoadError::Syntax(first) = &errors[0] else {
        panic!("malformed JSON must retain its syntax error");
    };
    assert!(errors.iter().all(|error| {
        matches!(error, super::JsonLoadError::Syntax(current) if Arc::ptr_eq(current, first))
    }));
    assert_eq!(store.json_parse_count(), 1);
    let work = observer.snapshot().work;
    assert_eq!(work["manifest.requests"], CONCURRENT_CALLERS as u64);
    assert_eq!(work["manifest.parses"], 1);
    assert_eq!(work["manifest.cache_hits"], (CONCURRENT_CALLERS - 1) as u64);
    assert_eq!(work["manifest.errors"], 1);
}

#[test]
fn concurrent_supplemental_reads_are_memoized_across_threads() {
    let known = fixture("alpha.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&known)));
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let store = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    let supplemental = fixture("beta.ts");
    let barrier = Arc::new(Barrier::new(CONCURRENT_CALLERS));

    let sources = std::thread::scope(|scope| {
        let handles = (0..CONCURRENT_CALLERS)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let supplemental = &supplemental;
                let store = &store;
                scope.spawn(move || {
                    barrier.wait();
                    store.read_path(supplemental).unwrap()
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });

    assert!(sources
        .iter()
        .all(|source| Arc::ptr_eq(source, &sources[0])));
    assert_eq!(store.physical_read_count(), 1);
    let work = observer.snapshot().work;
    assert_eq!(work["source.requests"], CONCURRENT_CALLERS as u64);
    assert_eq!(work["source.reads"], 1);
    assert_eq!(work["source.cache_hits"], (CONCURRENT_CALLERS - 1) as u64);
}

#[test]
fn reads_use_a_one_file_store_when_no_session_is_prepared() {
    let path = fixture("alpha.ts");
    let source = SourceStore::read_prepared_or_open(None, &path).unwrap();
    assert!(source.contains("alpha"));
    assert!(SourceStore::read_prepared_or_open(None, &fixture("missing.ts")).is_err());
}

#[test]
fn optional_json_parses_use_a_one_file_store_when_no_session_is_prepared() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore/workspace-symbol/package.json");
    let json = SourceStore::parse_json_optional(None, &path).unwrap();
    assert!(json.is_object());
    assert!(SourceStore::parse_json_optional(None, &fixture("missing.json")).is_none());
}

#[test]
fn invalid_utf8_source_projection_preserves_strict_errors_and_one_physical_read() {
    let path = fixture("invalid-utf8.ts");
    for source_first in [false, true] {
        let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
        let store = SourceStore::new(inventory);
        let first_source = source_first.then(|| store.read_source_path(&path).unwrap());
        let first_error = store.read_path(&path).unwrap_err();
        let second_error = store.read_path(&path).unwrap_err();
        assert_eq!(first_error.kind(), ErrorKind::InvalidData);
        assert!(Arc::ptr_eq(&first_error, &second_error));
        let source = store.read_source_path(&path).unwrap();
        let alias = path.parent().unwrap().join(".").join("invalid-utf8.ts");
        let alias_source = store.read_source_path(&alias).unwrap();
        assert_eq!(&*source, "\u{fffd}\u{fffd}x");
        assert!(Arc::ptr_eq(&source, &alias_source));
        if let Some(first_source) = first_source {
            assert!(Arc::ptr_eq(&source, &first_source));
        }
        assert_eq!(store.physical_read_count(), 1);
    }
}

#[test]
fn json_bom_is_accepted_once_without_changing_cached_source() {
    let path = fixture("bom.json");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let store = SourceStore::new(inventory);
    let first = store.parse_json_path(&path).unwrap();
    let second = store.parse_json_path(&path).unwrap();
    assert_eq!(first["name"], "@acme/bom");
    assert!(Arc::ptr_eq(&first, &second));
    assert!(store.read_path(&path).unwrap().starts_with('\u{FEFF}'));
    assert_eq!(store.physical_read_count(), 1);
    assert_eq!(store.json_parse_count(), 1);
}

#[test]
fn json_bom_does_not_hide_malformed_or_repeated_markers() {
    for name in ["bom-malformed.json", "bom-repeated.json"] {
        let path = fixture(name);
        let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
        let store = SourceStore::new(inventory);
        assert!(matches!(
            store.parse_json_path(&path),
            Err(super::JsonLoadError::Syntax(_))
        ));
    }
}

#[cfg(unix)]
#[test]
fn workflow_containment_caches_checkout_root_resolution_and_failures_once_per_root() {
    let root =
        crate::test_support::rule_fixture_root("github-actions-runner-policy").join("symlink-root");
    let workflows = ["local.yml", "inside.yml", "outside.yml", "caller.yml"]
        .map(|name| root.join(".github/workflows").join(name));
    let store = SourceStore::new(Arc::new(FileInventory::from_paths(&workflows)));
    let barrier = Arc::new(Barrier::new(workflows.len() * 2));

    std::thread::scope(|scope| {
        let handles = (0..workflows.len() * 2)
            .map(|index| {
                let barrier = Arc::clone(&barrier);
                let root = &root;
                let path = &workflows[index % workflows.len()];
                let store = &store;
                scope.spawn(move || {
                    barrier.wait();
                    store.workflow_in_root(root, path).unwrap()
                })
            })
            .collect::<Vec<_>>();
        let results: Vec<bool> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(results[0]);
        assert!(results[1]);
        assert!(!results[2]);
        assert!(results[3]);
    });
    assert_eq!(store.workflow_root_resolution_count(), 1);
    assert_eq!(store.workflow_path_resolution_count(), workflows.len());

    let missing_root = root.join("does-not-exist-root");
    let missing_a = missing_root.join(".github/workflows/a.yml");
    let missing_b = missing_root.join(".github/workflows/b.yml");
    let missing_store = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let first_err = missing_store
        .workflow_in_root(&missing_root, &missing_a)
        .unwrap_err();
    let second_err = missing_store
        .workflow_in_root(&missing_root, &missing_b)
        .unwrap_err();
    assert_eq!(first_err.kind(), ErrorKind::NotFound);
    assert!(Arc::ptr_eq(&first_err, &second_err));
    assert_eq!(missing_store.workflow_root_resolution_count(), 1);
    assert_eq!(missing_store.workflow_path_resolution_count(), 0);
}

#[test]
fn complexity_requests_leave_caller_span_storage_intact() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/rust-span-storage/src/branch.rs");
    let worker = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    worker.install(|| {
        let before = probe_span();
        let index = parsed_string_index(before);
        for _ in 0..3 {
            let store =
                SourceStore::new(FileInventory::from_paths(std::slice::from_ref(&path)).into());
            let source = store.read_path(&path).unwrap();
            let report = store.rust_complexity(&path, &source, "branch.rs").unwrap();
            assert_eq!(report.functions.len(), 1);
            assert_eq!(report.functions[0].complexity, 2);
        }
        assert_eq!(before.source_text().as_deref(), Some("probe"));
        assert_eq!(parsed_string_index(probe_span()), index + 1);
    });
}

fn probe_span() -> Span {
    let tokens: TokenStream = "probe".parse().unwrap();
    tokens.into_iter().next().unwrap().span()
}

fn parsed_string_index(span: Span) -> usize {
    // The fallback source map reports a monotonically assigned input index.
    span.file()
        .strip_prefix("<parsed string ")
        .unwrap()
        .strip_suffix('>')
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn msbuild_evaluates_once_per_request_and_project_path() {
    use crate::codebase::dotnet::DotnetProjectFacts;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/dotnet-test-plan/fixture/dotnet-clients/src");
    let app = root.join("App/App.csproj");
    let other = root.join("Fallback/Fallback.csproj");
    let inventory = Arc::new(FileInventory::from_paths(&[app.clone(), other.clone()]));
    let store = SourceStore::new(Arc::clone(&inventory));
    let calls = AtomicUsize::new(0);
    let evaluate = || {
        calls.fetch_add(1, Ordering::Relaxed);
        Ok(DotnetProjectFacts::default())
    };
    (0..CONCURRENT_CALLERS).into_par_iter().for_each(|_| {
        store.msbuild_project(&app, evaluate).unwrap();
    });
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    store.msbuild_project(&other, evaluate).unwrap();
    SourceStore::new(inventory)
        .msbuild_project(&app, evaluate)
        .unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 3);

    let failed = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &app,
    ))));
    let failure = failed.msbuild_project(&app, || Err("alias unavailable".to_owned()));
    assert_eq!(failure.unwrap_err(), "alias unavailable");
    assert_eq!(
        failed.msbuild_project(&app, evaluate).unwrap_err(),
        "alias unavailable"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 3);
}

mod samples;
