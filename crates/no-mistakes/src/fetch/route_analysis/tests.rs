use super::*;
use crate::codebase::import_lookup::ImportSources;
use crate::fetch::file_analysis::{analyze_file_from_visible_with_facts, VisibleFileAnalysis};
use crate::fetch::file_facts::ParsedFileCache;
use crate::fetch::types::SourceType;
use std::collections::{HashMap, HashSet};

#[test]
fn legacy_route_collection_analyzes_page_and_checks_parent_layout_candidates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-coverage/with-fetches/fixture")
        .canonicalize()
        .expect("saved fixture root should canonicalize");
    let route = Route {
        file: root.join("app/page.tsx"),
        pattern: "/".to_string(),
    };
    let mut cache = Cache {
        files: HashMap::new(),
        imports: HashMap::new(),
    };

    let fetches = collect_route_fetches(&route, &root.join("app"), &root, &mut cache)
        .expect("saved page fixture should analyze");

    assert!(
        fetches.iter().any(|fetch| {
            fetch.path == "/api/health"
                && fetch.file == "app/page.tsx"
                && fetch.source_type == SourceType::Page
        }),
        "{fetches:#?}"
    );
}

#[test]
fn visible_fetch_analysis_skips_unlisted_and_already_visited_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-coverage/with-fetches/fixture");
    let page = crate::codebase::ts_resolver::normalize_path(&root.join("app/page.tsx"));
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let mut cache = Cache {
        files: HashMap::new(),
        imports: HashMap::new(),
    };
    let paths = crate::codebase::ts_source::discover_visible_paths(&root);
    let imports = ImportSources::from_visible(&root, &paths, &session, None).unwrap();
    let lookup = imports.lookup(&session);
    let mut parsed_files = ParsedFileCache::default();
    let mut visited = HashSet::new();
    let mut fetches = Vec::new();
    let empty_visible = crate::fx::PathSet::default();

    let skipped = analyze_file_from_visible_with_facts(
        &page,
        (false, false),
        &mut VisibleFileAnalysis {
            session: &session,
            root: &root,
            visited: &mut visited,
            fetches: &mut fetches,
            cache: &mut cache,
            parsed_files: &mut parsed_files,
            visible_files: &empty_visible,
            lookup: &lookup,
        },
    )
    .unwrap();
    assert!(!skipped);
    assert!(fetches.is_empty());

    let visible: crate::fx::PathSet = [page.clone()].into_iter().collect();
    let first = analyze_file_from_visible_with_facts(
        &page,
        (false, false),
        &mut VisibleFileAnalysis {
            session: &session,
            root: &root,
            visited: &mut visited,
            fetches: &mut fetches,
            cache: &mut cache,
            parsed_files: &mut parsed_files,
            visible_files: &visible,
            lookup: &lookup,
        },
    )
    .unwrap();
    let after_first = fetches.len();
    let second = analyze_file_from_visible_with_facts(
        &page,
        (false, false),
        &mut VisibleFileAnalysis {
            session: &session,
            root: &root,
            visited: &mut visited,
            fetches: &mut fetches,
            cache: &mut cache,
            parsed_files: &mut parsed_files,
            visible_files: &visible,
            lookup: &lookup,
        },
    )
    .unwrap();
    assert!(!second);
    assert_eq!(fetches.len(), after_first);
    let _ = first;
}

#[test]
fn visible_fetch_analysis_names_an_import_whose_facts_failed_to_load() {
    let root = PathBuf::from("/repo");
    let parent = crate::codebase::ts_resolver::normalize_path(&root.join("page.tsx"));
    let child = crate::codebase::ts_resolver::normalize_path(&root.join("child.ts"));
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let mut cache = Cache {
        files: HashMap::new(),
        imports: HashMap::new(),
    };
    let paths = vec![parent.clone(), child.clone()];
    let imports = ImportSources::from_visible(&root, &paths, &session, None).unwrap();
    let lookup = imports.lookup(&session);
    let mut parsed_files = ParsedFileCache::default();
    parsed_files.insert(
        parent.clone(),
        crate::fetch::file_facts::ParsedFileFacts {
            has_use_client_directive: false,
            has_use_server_directive: false,
            fetches: Vec::new(),
            paths: Default::default(),
            imports: vec!["./child".to_string()],
            used_imports: vec!["./child".to_string()],
        },
    );
    parsed_files.insert_failure(
        child.clone(),
        no_mistakes_ts_facts::unread::Unread::source("child source unreadable"),
    );
    let visible: crate::fx::PathSet = paths.iter().cloned().collect();
    let mut visited = HashSet::new();
    let mut fetches = Vec::new();

    analyze_file_from_visible_with_facts(
        &parent,
        (false, false),
        &mut VisibleFileAnalysis {
            session: &session,
            root: &root,
            visited: &mut visited,
            fetches: &mut fetches,
            cache: &mut cache,
            parsed_files: &mut parsed_files,
            visible_files: &visible,
            lookup: &lookup,
        },
    )
    .expect("the parent is still analyzed");
    let incomplete = parsed_files.incomplete_files(&root);
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0].file, "child.ts");
    assert_eq!(incomplete[0].reason, "operational-error");
    assert_eq!(incomplete[0].message, "child source unreadable");
}
