use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_span::SourceType;
use std::path::{Path, PathBuf};

mod bun;
mod calls;
mod context;
mod gap;
mod launch;
mod literals;
mod resolve;
mod runtime;
mod shell_tag;
mod visitor;
mod web_server;

pub use gap::LaunchGap;
pub use resolve::looks_like_file_path;

/// What the launches of one file resolve to.
#[derive(Debug, Default)]
pub struct SpawnFacts {
    pub edges: Vec<SpawnEdge>,
    pub pending: Vec<PendingShell>,
    pub gaps: Vec<LaunchGap>,
}

/// A local tag only counts when the graph can verify its runtime export.
#[derive(Debug, Clone)]
pub struct PendingShell {
    pub source: String,
    pub name: String,
    pub edges: Vec<SpawnEdge>,
    pub gaps: Vec<LaunchGap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnEdge {
    /// File that contains the spawn call or webServer declaration.
    pub spawner: PathBuf,
    /// Resolved entry file that is launched.
    pub entry: PathBuf,
    /// Source byte where the launching call starts. `None` for `webServer`.
    pub offset: Option<u32>,
}

/// Extract all spawn edges from `source` at `file_path`, resolving entry paths
/// relative to `root`.
///
/// Detects, anywhere in the file:
/// - Playwright `webServer.command` literals.
/// - `exec` and `execSync` with a literal shell command.
/// - `spawn`, `spawnSync`, `execFile`, `execFileSync` with a literal script, or
///   a known runtime and a literal argument array.
/// - `fork('<module>')`, `Bun.spawn`, `Bun.spawnSync` and `` Bun.$`...` ``.
///
/// A script that cannot be read statically adds no edge — the
/// `process-spawn-static` guardrail enforces literal discipline in target
/// codebases.
pub fn extract_spawn_edges(source: &str, file_path: &Path, root: &Path) -> Vec<SpawnEdge> {
    let allocator = Allocator::default();
    let source_type = SourceType::tsx();
    let ret = no_mistakes_ts_facts::ast::parse(file_path, &allocator, source, source_type);
    extract_spawn_edges_from_program(&ret.program, source, file_path, root)
}

pub fn extract_spawn_edges_from_visible(
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
) -> Vec<SpawnEdge> {
    let allocator = Allocator::default();
    let source_type = SourceType::tsx();
    let ret = no_mistakes_ts_facts::ast::parse(file_path, &allocator, source, source_type);
    extract_spawn_edges_from_program_from_visible(
        &ret.program,
        source,
        file_path,
        root,
        visible_files,
    )
}

pub fn extract_spawn_edges_from_program(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
) -> Vec<SpawnEdge> {
    extract_spawn_facts_from_program(program, source, file_path, root, None).edges
}

pub fn extract_spawn_edges_from_program_from_visible(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
) -> Vec<SpawnEdge> {
    extract_spawn_facts_from_program(program, source, file_path, root, Some(visible_files)).edges
}

/// The edges of a parsed file, and the launches whose folder cannot be read.
pub fn extract_spawn_facts_from_program(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
) -> SpawnFacts {
    extract_spawn_facts_with_probes(program, source, file_path, root, visible_files, &|_| false)
}

/// Retain failed script probes that still cross a tracked directory link.
/// Resolution can fall back to a script in the repository root.
pub fn extract_spawn_facts_with_probes(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
    keep_probe: &dyn Fn(&Path) -> bool,
) -> SpawnFacts {
    // Only Bun launches need bindings.
    let semantic = (source.contains("Bun")
        || source.contains("bun")
        || (source.contains('`') && source.contains("import")))
    .then(|| {
        oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic
    });
    let mut visitor = visitor::SpawnVisitor {
        ctx: context::SpawnContext {
            file_path,
            source,
            root,
            visible_files,
            keep_probe,
            semantic: semantic.as_ref(),
            at: Default::default(),
            gaps: Default::default(),
        },
        chained: Vec::new(),
        pending: Vec::new(),
        edges: Vec::new(),
    };
    visitor.visit_program(program);
    SpawnFacts {
        edges: visitor.edges,
        pending: visitor.pending,
        gaps: visitor.ctx.gaps.into_inner(),
    }
}
