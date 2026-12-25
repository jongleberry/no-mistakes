use super::super::super::cli::Cli;
use super::super::super::report::types::{FetchSide, FinalReport};
use super::super::app_routes::{analyze_routes, AnalyzeRoutesContext};
use super::super::cache::Cache;
use super::run_with_base_root;
use no_mistakes::cli::Format;
use no_mistakes::codebase::import_lookup::ImportSources;
use no_mistakes::fetch::file_analysis::analyze_file;
use no_mistakes::fetch::PreparedImports;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-fetches/shared-call-sites/fixture")
}

fn page_file(root: &Path, page: &str) -> PathBuf {
    root.join(page)
}

fn call_line(path: &str, file: &str, line: usize, side: &str) -> String {
    format!("{path} {file}:{line} {side}")
}

fn side_name(side: &FetchSide) -> &'static str {
    match side {
        FetchSide::Client => "client",
        FetchSide::Server => "server",
    }
}

fn routes() -> Vec<&'static str> {
    "/1-way /2-way /3-way /a /all-ways /b /bound-action /bound-first /bound-once /bound-sides /bound-twice /c /cycle-left /cycle-right /twice-a /twice-b /twice-both"
        .split_whitespace()
        .collect()
}

fn expected_calls(route: &str) -> Vec<String> {
    match route {
        "/a" | "/b" | "/c" => vec![call_line("/api/panel", "src/shared/Panel.tsx", 2, "server")],
        "/1-way" | "/2-way" | "/3-way" | "/all-ways" => {
            vec![call_line("/api/ways", "src/ways/Shared.tsx", 2, "server")]
        }
        "/bound-action" => vec![call_line("/api/save", "src/bound/actions.ts", 4, "server")],
        "/bound-first" | "/bound-once" => vec![call_line(
            "/api/search",
            "src/bound/Search.tsx",
            4,
            "client",
        )],
        "/bound-sides" => vec![
            call_line("/api/user", "src/bound/user.ts", 2, "client"),
            call_line("/api/user", "src/bound/user.ts", 2, "server"),
        ],
        "/bound-twice" => vec![
            call_line("/api/pair-one", "src/bound/Pair.tsx", 4, "client"),
            call_line("/api/pair-two", "src/bound/Pair.tsx", 5, "client"),
        ],
        "/cycle-left" | "/cycle-right" => vec![
            call_line("/api/cycle-left", "src/cycle/Left.tsx", 4, "server"),
            call_line("/api/cycle-right", "src/cycle/Right.tsx", 4, "server"),
        ],
        "/twice-a" | "/twice-b" | "/twice-both" => vec![
            call_line("/api/twice", "src/twice/Caller.tsx", 2, "server"),
            call_line("/api/twice", "src/twice/Caller.tsx", 3, "server"),
        ],
        _ => panic!("unexpected route {route}"),
    }
}

fn expected() -> BTreeMap<String, Vec<String>> {
    routes()
        .into_iter()
        .map(|route| (route.to_string(), expected_calls(route)))
        .collect()
}

fn index_report(report: &FinalReport) -> BTreeMap<String, Vec<String>> {
    report
        .routes
        .iter()
        .map(|route| {
            let calls = route
                .api_calls
                .iter()
                .map(|call| call_line(&call.path, &call.file, call.line, side_name(&call.side)))
                .collect();
            (route.route.clone(), calls)
        })
        .collect()
}

fn routed_calls(root: &Path, reverse: bool) -> BTreeMap<String, Vec<String>> {
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
        no_mistakes::diagnostics::current(),
    );
    let root = root.canonicalize().expect("fixture root");
    let snapshot = session.visible_paths(&root);
    let visible_paths = snapshot.paths_for(&root);
    let visible_files = visible_paths
        .iter()
        .map(|path| no_mistakes::codebase::ts_resolver::normalize_path(path))
        .collect::<no_mistakes::fx::PathSet>();
    let imports = ImportSources::from_visible(&root, &visible_paths, &session, None)
        .expect("fixture imports");
    let lookup = imports.lookup(&session);
    let prepared = PreparedImports {
        visible_files: &visible_files,
        lookup: &lookup,
    };
    let frontend_root = root.join("app");
    let route_paths = snapshot.paths_for(&frontend_root);
    let mut all_routes = no_mistakes::routes::collect_routes_from_visible_paths(
        &frontend_root,
        &route_paths,
        &["page", "route"],
    );
    if reverse {
        all_routes.reverse();
    }
    let mut cache = Cache {
        files: HashMap::new(),
        imports: HashMap::new(),
    };
    let mut parsed_files = no_mistakes::fetch::ParsedFileCache::default();
    let (reports, _) = analyze_routes(
        all_routes,
        AnalyzeRoutesContext {
            target_specs: &[],
            frontend_root: &frontend_root,
            root: &root,
            cache: &mut cache,
            session: &session,
            parsed_files: &mut parsed_files,
            prepared,
        },
    )
    .expect("routes should analyze");
    reports
        .into_iter()
        .map(|route| {
            let calls = route
                .api_calls
                .into_iter()
                .map(|call| call_line(&call.path, &call.file, call.line, side_name(&call.side)))
                .collect();
            (route.route, calls)
        })
        .collect()
}

#[test]
fn shared_call_sites_are_listed_once_in_either_route_order() {
    let root = fixture();
    let cli = Cli {
        root: PathBuf::from("."),
        config: None,
        format: Format::Json,
        json: true,
        targets: vec![],
    };
    let report = run_with_base_root(&root, &cli).expect("fetches should run");
    assert!(
        report.incomplete_files.is_empty(),
        "{:?}",
        report.incomplete_files
    );
    let forward = index_report(&report);
    let reverse = routed_calls(&root, true);
    assert_eq!(
        forward,
        routed_calls(&root, false),
        "discovery order must match the fetches run"
    );
    assert_eq!(forward, reverse, "route order changed the call sites");
    assert_eq!(forward, expected());
}

include!("shared_call_sites_tests/legacy.rs");
