//! Rejects a file or an export name that does not exist. Without this, a typo
//! gives the same empty report as a file that nothing depends on.

use super::{
    graph, has_callable_relationship, parse_entrypoint, raw_package_name, relationship_filter,
    EdgeKind, Entrypoint, NodeId, SharedTraversalContext, TraverseArgs,
};
use crate::codebase::missing_paths::{not_a_file, unknown_paths};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_symbols::{ExportKind, FileSymbols};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// An entrypoint argument also takes package names. Without one of these
/// extensions, a name that is not on disk stays a package.
const PATH_EXTENSIONS: &[&str] = &[
    "cjs", "cs", "css", "cts", "dart", "ex", "exs", "go", "java", "js", "json", "jsx", "kt", "kts",
    "md", "mjs", "mts", "php", "py", "rb", "rs", "scss", "sql", "swift", "tf", "ts", "tsx", "yaml",
    "yml",
];

/// A path argument that is not on disk.
struct MissingArgument {
    index: usize,
    raw: PathBuf,
    /// Where the argument could be: below the root or the working directory.
    candidates: Vec<PathBuf>,
}

impl SharedTraversalContext {
    /// The graph can still know a missing argument as an imported package.
    pub(super) fn has_missing_paths(&self, args: &TraverseArgs, cwd: &Path) -> bool {
        !self.missing_arguments(args, cwd).is_empty()
    }

    pub(super) fn reject_unknown_entrypoints(
        &self,
        args: &TraverseArgs,
        entrypoints: &[Entrypoint],
        allowed: Option<&HashSet<EdgeKind>>,
        cwd: &Path,
    ) -> Result<()> {
        let missing = self.missing_arguments(args, cwd);
        let candidates = missing.iter().flat_map(|argument| &argument.candidates);
        let unknown = unknown_paths(&self.root, candidates.cloned(), None)?;
        for argument in &missing {
            if argument
                .candidates
                .iter()
                .all(|path| unknown.contains(path))
                && !self.graph_has_node(&entrypoints[argument.index].node)?
            {
                return Err(not_a_file(&argument.raw));
            }
        }
        // A callable relationship also starts at functions that are not exported.
        if has_callable_relationship(allowed) {
            return Ok(());
        }
        entrypoints.iter().try_for_each(|entrypoint| {
            entrypoint.symbol.as_ref().map_or(Ok(()), |symbol| {
                self.reject_unknown_export(&entrypoint.file, symbol)
            })
        })
    }

    pub(super) fn reject_unknown_flow_target(
        &self,
        options: &crate::flow_query::FlowOptions,
        node: &NodeId,
    ) -> Result<()> {
        let (raw, symbol) = parse_entrypoint(&options.target);
        let path = normalize_path(&crate::config::resolve(&self.root, &raw));
        let unknown = unknown_paths(&self.root, [path.clone()], None)?;
        if !unknown.is_empty() && !self.graph_has_node(node)? {
            return Err(not_a_file(&raw));
        }
        let allowed = relationship_filter(&options.relationships);
        match (node, symbol) {
            (NodeId::Symbol { .. }, Some(symbol))
                if !has_callable_relationship(allowed.as_ref()) =>
            {
                self.reject_unknown_export(&path, &symbol)
            }
            _ => Ok(()),
        }
    }

    fn missing_arguments(&self, args: &TraverseArgs, cwd: &Path) -> Vec<MissingArgument> {
        let structured = &args.file_entrypoints_are_structured;
        let arguments = args.files.iter().enumerate().map(|(index, file)| {
            let raw = if structured.get(index) == Some(&true) {
                file.clone()
            } else {
                parse_entrypoint(&file.display().to_string()).0
            };
            let candidates = [&self.root, cwd]
                .map(|base: &Path| normalize_path(&crate::config::resolve(base, &raw)))
                .to_vec();
            MissingArgument {
                index,
                raw,
                candidates,
            }
        });
        arguments
            .filter(|argument| !argument.candidates.iter().any(|path| path.exists()))
            .filter(|argument| looks_like_path(&argument.raw, &self.dataset.workspace()))
            .collect()
    }

    fn graph_has_node(&self, node: &NodeId) -> Result<bool> {
        if self.graph.is_none() && self.facts.is_none() {
            return Ok(false);
        }
        let graph: std::sync::Arc<graph::DepGraph> = self.graph_shared()?;
        Ok(graph.has_reverse_node(node) || graph.dependencies_of_node(node).is_some())
    }

    fn graph_has_named_queue_job(&self, file: &Path, label: &str) -> Result<bool> {
        if self.graph.is_none() && self.facts.is_none() {
            return Ok(false);
        }
        Ok(!self
            .graph_shared()?
            .named_queue_jobs(file, label)
            .is_empty())
    }

    /// Reject a name only when the file's exports are fully known.
    fn reject_unknown_export(&self, file: &Path, symbol: &str) -> Result<()> {
        let facts = self.facts.as_ref().and_then(|facts| facts.get(file));
        let symbols = facts
            .filter(|facts| facts.parse_error.is_none() && facts.operational_error.is_none())
            .and_then(|facts| facts.symbols.as_ref());
        if symbols.is_none_or(|symbols| may_export(symbols, file, symbol)) {
            return Ok(());
        }
        // `file#name` also names a queue job, and an import can still name an
        // export that was removed.
        let interner = self.session.interner();
        if self.graph_has_node(&NodeId::queue_job_in(interner, file, symbol))?
            || self.graph_has_named_queue_job(file, symbol)?
            || self.graph_has_node(&NodeId::symbol_in(interner, file, symbol))?
        {
            return Ok(());
        }
        let file = crate::codebase::ts_source::relative_slash_path(&self.root, file);
        anyhow::bail!("{file} exports no `{symbol}`")
    }
}

fn may_export(symbols: &FileSymbols, file: &Path, name: &str) -> bool {
    let is_default = name == "default";
    let exported = symbols.exports.iter().any(|export| match export.kind {
        ExportKind::Default => is_default,
        // `export *` forwards every name but `default`; `require()` forwards all.
        _ if export.name == "*" => !is_default || export.is_require,
        _ => export.name == name,
    });
    let extension = file.extension().and_then(OsStr::to_str);
    let common_js = matches!(extension, Some("js" | "cjs" | "cts"));
    exported || symbols.incomplete_cjs_exports || (is_default && common_js)
}

fn looks_like_path(raw: &Path, workspace: &IndexedWorkspaceMap) -> bool {
    let text = RepoPath::slash_portable_cow(raw);
    if text.starts_with('.') || raw.is_absolute() {
        return true;
    }
    let Some(extension) = raw.extension().and_then(OsStr::to_str) else {
        return false;
    };
    // `github.com/nats-io/nats.go` is a Go module.
    let host = text
        .split_once('/')
        .is_some_and(|(first, _)| first.contains('.'));
    PATH_EXTENSIONS.contains(&extension)
        && !(extension == "go" && host)
        && !raw_package_name(&text).is_some_and(|name| is_declared_package(&name, workspace))
}

fn is_declared_package(name: &str, workspace: &IndexedWorkspaceMap) -> bool {
    workspace.root_dependency_names().contains(name)
        || workspace.package_by_name(name).is_some()
        || workspace.manifest_dirs.iter().any(|directory| {
            workspace
                .manifest_dependency_names(&directory.join("package.json"))
                .is_some_and(|names| names.iter().any(|dependency| dependency == name))
        })
}
