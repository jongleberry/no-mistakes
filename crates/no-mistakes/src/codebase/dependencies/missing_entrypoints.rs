//! Rejects a file or an export name that does not exist. Without this, a typo
//! gives the same empty report as a file that nothing depends on.

use super::{
    graph, has_callable_relationship, parse_entrypoint, relationship_filter, EdgeKind, Entrypoint,
    NodeId, SharedTraversalContext, TraverseArgs,
};
use crate::codebase::missing_paths::{
    classify_missing_paths, not_a_file, unknown_paths, DELETED_EARLIER_FILE,
};
use crate::codebase::ts_resolver::{normalize_path, TsConfigDiagnostic, TsConfigDiagnosticKind};
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod classify;
use classify::looks_like_path;
pub(crate) use classify::may_export;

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
    ) -> Result<Vec<TsConfigDiagnostic>> {
        let missing = self.missing_arguments(args, cwd);
        let candidates = missing.iter().flat_map(|argument| &argument.candidates);
        let classified = classify_missing_paths(&self.root, candidates.cloned(), None)?;
        let mut diagnostics = Vec::new();
        let mut seen_warned = HashSet::new();
        for argument in &missing {
            let known_present = argument.candidates.iter().any(|path| {
                !classified.unknown.contains(path) && !classified.warned.contains_key(path)
            });
            if known_present {
                continue;
            }
            if self.graph_has_node(&entrypoints[argument.index].node)? {
                continue;
            }
            let warned = argument
                .candidates
                .iter()
                .find_map(|path| {
                    classified
                        .warned
                        .get(path)
                        .filter(|detail| **detail == DELETED_EARLIER_FILE)
                        .map(|detail| (path, *detail))
                })
                .or_else(|| {
                    let root_candidate = argument.candidates.first()?;
                    classified
                        .warned
                        .get(root_candidate)
                        .map(|detail| (root_candidate, *detail))
                });
            if let Some((path, detail)) = warned {
                if seen_warned.insert(path.clone()) {
                    diagnostics.push(TsConfigDiagnostic {
                        kind: TsConfigDiagnosticKind::DeletedEntrypoint,
                        config: None,
                        file: Some(path.clone()),
                        line: None,
                        detail: detail.into(),
                        candidates: Vec::new(),
                    });
                }
                continue;
            }
            return Err(not_a_file(&argument.raw));
        }
        // A callable relationship also starts at functions that are not exported.
        if !has_callable_relationship(allowed) {
            entrypoints.iter().try_for_each(|entrypoint| {
                if seen_warned.contains(&entrypoint.file) {
                    return Ok(());
                }
                entrypoint.symbol.as_ref().map_or(Ok(()), |symbol| {
                    self.reject_unknown_export(&entrypoint.file, symbol)
                })
            })?;
        }
        Ok(diagnostics)
    }

    pub(super) fn reject_unknown_flow_target(
        &self,
        options: &crate::flow_query::FlowOptions,
        node: &NodeId,
    ) -> Result<()> {
        let (raw, symbol) = parse_entrypoint(&options.target);
        let path = normalize_path(&crate::config::resolve(&self.root, &raw));
        crate::config::require_in_root(&self.root, &path, "input file")?;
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
            || self
                .symbol_index_shared()?
                .has_explicit_importers(file, symbol)
        {
            return Ok(());
        }
        let file = crate::codebase::ts_source::relative_slash_path(&self.root, file);
        anyhow::bail!("{file} exports no `{symbol}`")
    }
}
