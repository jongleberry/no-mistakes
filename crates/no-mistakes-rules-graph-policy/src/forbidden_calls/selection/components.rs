use super::{ApplicationCheck, DepGraph, NodeId, Result, RuleFinding, Traversal, RULE_ID};
use no_mistakes_core::codebase::dependencies::graph::{CallRoot, ComponentLoads};
use no_mistakes_core::codebase::rules::call_policy::root::CallbackSelector;
use no_mistakes_core::codebase::rules::graph_source_prerequisites::{
    require_files, require_import_sources,
};
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_source::{is_component, relative_slash_path};
use no_mistakes_core::fx::fx_set;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct Scripts<'a> {
    graph: &'a DepGraph,
    filter: &'a RulePathFilter,
    configured: BTreeSet<PathBuf>,
    gaps: Vec<(&'a Path, Option<&'a Path>, &'a str)>,
}

impl<'a> Scripts<'a> {
    pub(super) fn new(input: &ApplicationCheck<'a>, filter: &'a RulePathFilter) -> Self {
        Self {
            graph: input.graph,
            filter,
            configured: BTreeSet::new(),
            gaps: input.graph.component_script_gaps(true),
        }
    }

    pub(super) fn expand(
        &mut self,
        root: &CallRoot,
        callback: Option<&CallbackSelector>,
        mut select: impl FnMut(&Path, &CallbackSelector) -> Result<Vec<NodeId>>,
    ) -> Result<Option<Vec<NodeId>>> {
        let files = match root {
            CallRoot::Files { files } => files.as_slice(),
            CallRoot::File(file) | CallRoot::Module(file) | CallRoot::Function { file, .. } => {
                std::slice::from_ref(file)
            }
        };
        let mut nodes = if callback.is_some() {
            Vec::new()
        } else {
            self.graph.expand_call_roots(std::slice::from_ref(root))
        };
        for file in files {
            if let Some(selector) = callback {
                nodes.extend(select(file, selector)?);
            }
            if !is_component(file) {
                continue;
            }
            self.configured.insert(file.clone());
            for path in self.graph.scripts_for_component(file) {
                if self.graph.parse_error(path).is_some() {
                    continue;
                }
                if let Some(selector) = callback {
                    nodes.extend(select(path, selector)?);
                    continue;
                }
                let projected = match root {
                    CallRoot::Module(_) => CallRoot::Module(path.clone()),
                    CallRoot::Function { symbol, .. } => CallRoot::Function {
                        file: path.clone(),
                        symbol: symbol.clone(),
                    },
                    CallRoot::Files { .. } | CallRoot::File(_) => CallRoot::File(path.clone()),
                };
                nodes.extend(self.graph.expand_call_roots(&[projected]));
            }
        }
        if nodes.is_empty()
            && self
                .gaps
                .iter()
                .any(|(path, _, _)| files.iter().any(|file| file == *path))
        {
            return Ok(None);
        }
        Ok(Some(nodes))
    }

    pub(super) fn select(
        self,
        input: &ApplicationCheck<'_>,
        roots: &[NodeId],
    ) -> Result<(Vec<(u32, RuleFinding)>, ComponentLoads)> {
        let graph = self.graph;
        let transitive = matches!(input.options.traversal, Traversal::Transitive);
        if !graph.has_component_inputs() {
            if transitive {
                require_import_sources(RULE_ID, graph, roots, None)?;
            }
            return Ok(Default::default());
        }
        let required = if transitive {
            graph.import_sources_with_projection(roots, None, None)
        } else {
            super::root_files(roots).into_iter().collect()
        };
        let mut imported = fx_set();
        let mut handled = fx_set();
        for (owner, scripts) in graph.component_scripts() {
            if required.contains(owner) {
                if transitive {
                    imported.insert(NodeId::file(owner));
                }
                handled.extend(scripts.iter());
            }
        }
        if transitive && graph.parse_errors().next().is_some() {
            require_files(
                RULE_ID,
                graph,
                required.iter().filter(|p| !handled.contains(*p)).cloned(),
            )?;
        }
        let gaps = self
            .gaps
            .into_iter()
            .filter(|(path, script, _)| {
                is_component(path)
                    && (self.configured.contains(*path) || required.contains(*path))
                    && self.filter.is_match(script.unwrap_or(path))
            })
            .map(|(owner, script, reason)| {
                let path = if self.filter.is_match(owner) {
                    owner
                } else {
                    script.unwrap_or(owner)
                };
                (
                    0,
                    RuleFinding {
                        rule: RULE_ID.into(),
                        file: relative_slash_path(input.root, path),
                        line: 1,
                        target: Some("unknown component script".into()),
                        message: input.application.with_message(format!(
                            "cannot check calls in component script: {reason}"
                        )),
                        import: None,
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    },
                )
            })
            .collect();
        Ok((
            gaps,
            graph.component_loads(&required, imported, input.facts),
        ))
    }
}
