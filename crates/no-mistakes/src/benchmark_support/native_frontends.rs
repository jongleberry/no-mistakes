use crate::codebase::dotnet::{collect_dotnet_facts_with_sources, configured_projects};
use crate::codebase::swift::collect_swift_facts_with_toolchain;
use crate::codebase::ts_source::{discover_visible_paths, FileInventory, SourceStore};
use crate::config::v2::schema::DotnetConfig;
use std::path::PathBuf;
use std::sync::Arc;

/// Stable fixture inputs for the Swift and .NET production fact collectors.
pub struct NativeFrontendFixture {
    swift_root: PathBuf,
    swift_files: Vec<PathBuf>,
    swift_packages: Vec<String>,
    dotnet_root: PathBuf,
    dotnet_files: Vec<PathBuf>,
    dotnet_config: DotnetConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFrontendSummary {
    pub files: usize,
    pub parsed_files: usize,
    pub physical_reads: usize,
}

impl NativeFrontendSummary {
    /// Saved Swift fixture counts shared by the collector test and benchmark preflight.
    pub const EXPECTED_SWIFT: Self = Self {
        files: 15,
        parsed_files: 5,
        physical_reads: 7,
    };

    /// Saved .NET fixture counts shared by the collector test and benchmark preflight.
    pub const EXPECTED_DOTNET: Self = Self {
        files: 12,
        parsed_files: 5,
        physical_reads: 7,
    };
}

pub fn native_frontend_fixture() -> NativeFrontendFixture {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let test_cases = no_mistakes_invocation::RepoPath::resolve_os_path(
        &manifest,
        "../../test-cases/codebase-analysis",
    );
    let swift_root = normalize(no_mistakes_invocation::RepoPath::resolve_os_path(
        &test_cases,
        "swift-test-plan/fixture",
    ));
    let dotnet_root = normalize(no_mistakes_invocation::RepoPath::resolve_os_path(
        &test_cases,
        "dotnet-test-plan/fixture",
    ));
    NativeFrontendFixture {
        swift_files: discover_visible_paths(&swift_root),
        swift_root,
        swift_packages: vec!["swift-clients/core".into(), "swift-clients/ui".into()],
        dotnet_files: discover_visible_paths(&dotnet_root),
        dotnet_root,
        dotnet_config: DotnetConfig {
            solutions: vec!["dotnet-clients/App.sln".into()],
            ..DotnetConfig::default()
        },
    }
}

pub fn collect_swift_frontend_facts(fixture: &NativeFrontendFixture) -> NativeFrontendSummary {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&fixture.swift_files)));
    let facts = collect_swift_facts_with_toolchain(
        &fixture.swift_root,
        &fixture.swift_files,
        &fixture.swift_packages,
        None,
        Some(&sources),
    );
    NativeFrontendSummary {
        files: fixture.swift_files.len(),
        parsed_files: facts.files.len(),
        physical_reads: sources.physical_read_count(),
    }
}

pub fn collect_dotnet_frontend_facts(fixture: &NativeFrontendFixture) -> NativeFrontendSummary {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&fixture.dotnet_files)));
    let projects = configured_projects(&fixture.dotnet_root, &fixture.dotnet_config);
    let facts = collect_dotnet_facts_with_sources(
        &fixture.dotnet_root,
        &fixture.dotnet_files,
        &projects,
        Some(&sources),
    );
    NativeFrontendSummary {
        files: fixture.dotnet_files.len(),
        parsed_files: facts.files.len(),
        physical_reads: sources.physical_read_count(),
    }
}

fn normalize(path: PathBuf) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&path)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "native_frontends/tests.rs"]
mod tests;
