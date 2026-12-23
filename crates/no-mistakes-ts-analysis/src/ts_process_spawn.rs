use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_span::SourceType;
use std::path::{Path, PathBuf};

mod bindings;
mod bun;
mod calls;
mod context;
mod launch;
mod literals;
mod resolve;
mod runtime;
mod shell_tag;
mod visitor;
mod web_server;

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
    extract_spawn_edges_from_program_inner(program, source, file_path, root, None)
}

pub fn extract_spawn_edges_from_program_from_visible(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
) -> Vec<SpawnEdge> {
    extract_spawn_edges_from_program_inner(program, source, file_path, root, Some(visible_files))
}

fn extract_spawn_edges_from_program_inner(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
) -> Vec<SpawnEdge> {
    // Bindings are only needed where a launch can be written.
    let semantic = ["Bun", "bun", "spawn", "exec", "fork"]
        .iter()
        .any(|name| source.contains(name))
        .then(|| {
            oxc_semantic::SemanticBuilder::new()
                .with_build_nodes(true)
                .build(program)
                .semantic
        });
    let mut visitor = visitor::SpawnVisitor {
        ctx: context::SpawnContext {
            file_path,
            root,
            visible_files,
            semantic: semantic.as_ref(),
        },
        chained: Vec::new(),
        edges: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.edges
}
