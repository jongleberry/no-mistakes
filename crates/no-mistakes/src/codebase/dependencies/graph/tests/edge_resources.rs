use super::*;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join("test-plan")
        .join(path)
}

#[path = "../edge_resources_tests/diagnostics.rs"]
mod diagnostics;
#[path = "../edge_resources_tests/emitted_urls.rs"]
mod emitted_urls;
#[path = "../edge_resources_tests/factory_constructors.rs"]
mod factory_constructors;
#[path = "../edge_resources_tests/literal_directories.rs"]
mod literal_directories;
#[path = "../edge_resources_tests/reachability.rs"]
mod reachability;
#[path = "../edge_resources_tests/resolution.rs"]
mod resolution;
#[path = "../edge_resources_tests/resolution_globs.rs"]
mod resolution_globs;

fn collect_resource_edges(
    root: &Path,
    files: &[PathBuf],
    facts: &dyn TsFactLookup,
    candidates: &[PathBuf],
    interner: &PathInterner,
) -> (Vec<Edge>, ResourceEdgeDetails, Vec<ResourceGraphDiagnostic>) {
    let config = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let workspace = Default::default();
    let module_urls = |importer: &Path, call: &ResourceCall| {
        module_url_candidates(call, importer, &ImportResolver::new(&config), &workspace)
    };
    collect_timed_resource_edges(
        root,
        files,
        facts,
        candidates,
        interner,
        false,
        &module_urls,
    )
    .0
}
