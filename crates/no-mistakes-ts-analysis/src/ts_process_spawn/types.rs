#[derive(Debug, Clone, PartialEq)]
pub struct SpawnEdge {
    /// File that contains the spawn call or webServer declaration.
    pub spawner: PathBuf,
    /// Resolved entry file that is launched.
    pub entry: PathBuf,
}

/// Extract all spawn edges from `source` at `file_path`, resolving entry paths
/// relative to `root`.
///
/// Detects:
/// - Playwright `defineConfig({ webServer: [{ command: '<literal>', cwd?: '<literal>' }] })`
/// - `spawn('<cmd>', args?, opts?)`, `execFile('<cmd>', ...)`, `fork('<module>', ...)`
/// - `exec('<shell command>', ...)` with a string-literal shell command
///
/// String-literal commands are tokenized; env-var assignments (`VAR=value`) are
/// stripped, runtime prefixes (`node`, `tsx`, `npx`) are stripped, and the
/// remaining token is resolved as a file path.
///
/// Template literals whose expressions only appear before the file-path token
/// are also accepted — quasis are concatenated (interpolated values replaced with
/// empty string) and tokenized as above.
///
/// Non-literal arguments (dynamic expressions, ternaries, variable references)
/// are silently skipped — the `process-spawn-static` guardrail enforces literal
/// discipline in target codebases.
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

struct SpawnContext<'a> {
    file_path: &'a Path,
    root: &'a Path,
    visible_files: Option<&'a dyn crate::ts_resolver::VisiblePathLookup>,
    semantic: Option<&'a oxc_semantic::Semantic<'a>>,
}

fn extract_spawn_edges_from_program_inner(
    program: &Program<'_>,
    source: &str,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
) -> Vec<SpawnEdge> {
    let semantic = bun_semantic(program, source);
    let ctx = SpawnContext {
        file_path,
        root,
        visible_files,
        semantic: semantic.as_ref(),
    };
    let mut results = Vec::new();

    for stmt in &program.body {
        collect_from_stmt(stmt, &ctx, &mut results);
    }

    results
}
include!("bun.rs");
include!("bun_edges.rs");
