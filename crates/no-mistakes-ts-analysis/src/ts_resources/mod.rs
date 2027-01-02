//! Static extraction of file reads, globs, and module and worker URLs.
//!
//! This intentionally consumes the already-parsed OXC program. It never
//! evaluates JavaScript or loads a glob implementation.

pub(crate) mod assignment_targets;
pub(crate) mod bindings;
mod bindings_calls;
mod bindings_require;
mod paths;
mod utf8;
pub use utf8::module_text_reads;
mod visitor;
mod visitor_aggregates;
mod visitor_bindings;
mod visitor_bun;
mod visitor_calls;
mod visitor_file_helpers;
mod visitor_file_paths;
mod visitor_file_reads;
mod visitor_node;
mod visitor_paths;
mod visitor_proto;
mod visitor_proto_options;
mod visitor_scopes;
mod visitor_scripts;
mod visitor_urls;
mod visitor_vars;
mod visitor_visit;
mod visitor_walk;

use crate::ts_resolver::normalize_path;
use no_mistakes_ts_facts::extract::CallableId;
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};
use visitor::ResourceVisitor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum ResourceCallKind {
    HtmlBundle,
    ReadFile,
    ReadFileSync,
    ReadDirectory,
    ReadDirectorySync,
    Glob,
    GlobSync,
    /// `new URL("./file", import.meta.url)`: names a file, which may never be read.
    ModuleUrl,
    /// The same URL as the script of a `Worker` or `SharedWorker`.
    WorkerUrl,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourcePathBase {
    AnalysisRoot,
    SourceModule,
    /// Search in declaration order before falling back to the analysis root.
    IncludeDirs(std::sync::Arc<[ResourcePath]>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourcePath {
    pub value: String,
    pub base: ResourcePathBase,
}

impl ResourcePath {
    /// Include directories precede the ordinary root-relative lookup.
    pub fn include_paths(&self) -> impl Iterator<Item = Self> + '_ {
        let dirs: &[Self] = match &self.base {
            ResourcePathBase::IncludeDirs(dirs) => dirs,
            _ => &[],
        };
        dirs.iter().map(|dir| Self {
            value: if dir.value.is_empty() {
                self.value.clone()
            } else {
                format!("{}/{}", dir.value, self.value)
            },
            base: dir.base.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceCall {
    pub kind: ResourceCallKind,
    pub path: ResourcePath,
    pub cwd: Option<ResourcePath>,
    pub line: usize,
    /// Byte offset distinguishes module URLs sharing a source line.
    pub url_start: Option<u32>,
    pub function_scope: Option<String>,
    pub function_scope_id: Option<CallableId>,
}

impl ResourceCall {
    /// The path that a `new URL("./file", import.meta.url)` in `importer` names,
    /// or `None` for a file read or a glob.
    pub fn module_url_path(&self, importer: &Path) -> Option<PathBuf> {
        let is_url = matches!(
            self.kind,
            ResourceCallKind::ModuleUrl | ResourceCallKind::WorkerUrl
        );
        let directory = importer.parent().filter(|_| is_url)?;
        Some(normalize_path(&directory.join(&self.path.value)))
    }

    /// Whether the path says that it is relative. A bundler may resolve any other
    /// path, such as `@/worker.ts` or `package/worker.js`, as a module.
    pub fn names_relative_path(&self) -> bool {
        self.path.value.starts_with("./") || self.path.value.starts_with("../")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum ResourceDiagnosticKind {
    DynamicPath,
    DynamicPattern,
    DynamicCwd,
    /// A literal glob that the glob parser rejects. Found when it is expanded.
    UnsupportedPattern,
    UnreadableHtmlBundle,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceDiagnostic {
    pub kind: ResourceDiagnosticKind,
    pub line: usize,
    pub function_scope: Option<String>,
    pub function_scope_id: Option<CallableId>,
}

#[derive(Debug, Clone, Default)]
pub struct ResourceFacts {
    pub calls: Vec<ResourceCall>,
    pub diagnostics: Vec<ResourceDiagnostic>,
}

/// Extract resource calls from the parser-owned program. Bindings must originate
/// from a supported module, or be the global `URL`, `Worker` or `SharedWorker`;
/// identically named local functions and classes are ignored.
pub fn extract(program: &Program<'_>, source: &str) -> ResourceFacts {
    extract_with_mock_candidate(program, source).0
}

/// Flag possible factory-free mocks during the resource walk. The caller checks
/// runner bindings before adding any edges.
pub fn extract_with_mock_candidate(program: &Program<'_>, source: &str) -> (ResourceFacts, bool) {
    let mut visitor = ResourceVisitor {
        source,
        ..ResourceVisitor::default()
    };
    for statement in &program.body {
        if let oxc_ast::ast::Statement::ImportDeclaration(import) = statement {
            visitor.register_import(import);
        }
    }
    visitor.predeclare_statement_bindings(&program.body);
    visitor.predeclare_var_bindings_in_statements(&program.body);
    oxc_ast_visit::Visit::visit_program(&mut visitor, program);
    visitor.finish_file_helpers();
    visitor.facts.calls.sort_by(|left, right| {
        (left.line, left.kind, &left.path.value, &left.function_scope).cmp(&(
            right.line,
            right.kind,
            &right.path.value,
            &right.function_scope,
        ))
    });
    visitor.facts.calls.dedup();
    visitor.facts.diagnostics.sort_by(|left, right| {
        (left.line, left.kind, &left.function_scope).cmp(&(
            right.line,
            right.kind,
            &right.function_scope,
        ))
    });
    visitor.facts.diagnostics.dedup();
    (visitor.facts, visitor.mock_candidate)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod basic_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod proto_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod review_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod semantics_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
