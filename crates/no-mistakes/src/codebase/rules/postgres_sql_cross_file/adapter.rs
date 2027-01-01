use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId, TsFactLookup};
use no_mistakes_postgres_engine::sql_cross_file_prepared::{
    Dependencies, Edge, Facts, FileFacts, Graph, Target,
};
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_ts_facts::extract::{CallableId, InvocationKind, ValueFlowFacts};
use std::path::{Path, PathBuf};

impl Facts for CheckFactMap {
    fn graph_file_universe(&self) -> &[PathBuf] {
        self.graph_file_universe()
    }
    fn get_ts_facts(&self, path: &Path) -> Option<FileFacts<'_>> {
        let ts = TsFactLookup::get_ts_facts(self, path)?;
        Some(FileFacts {
            value_flow: &ts.value_flow,
            parse_error: ts.parse_error.as_deref(),
            operational_error: ts.operational_error.as_deref(),
            imports: &ts.imports,
            imported_bindings: &ts.imported_bindings,
            exported_bindings: &ts.exported_bindings,
            function_calls: ts.function_calls(),
            callable_bindings: &ts.callable_bindings,
            callable_scope_ids: &ts.callable_scope_ids,
            star_reexport_specifiers: &ts.star_reexport_specifiers,
            eager_require_specifiers: &ts.eager_require_specifiers,
        })
    }
    fn ts_files(&self) -> Box<dyn Iterator<Item = (&PathBuf, &ValueFlowFacts)> + '_> {
        Box::new(
            self.ts
                .iter()
                .map(|(path, facts)| (path, &facts.ts.value_flow)),
        )
    }
    fn embedded_sql(
        &self,
        path: &Path,
        options: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&EmbeddedSqlFileFacts> {
        (crate::codebase::postgres_analysis::hooks().embedded_sql)(self, path, options)
    }
}

impl Graph for DepGraph {
    fn dependencies(&self, file: &Path) -> Option<Dependencies<'_>> {
        let edges = self.dependencies_of_node(&NodeId::file(file))?;
        Some(Box::new(edges.iter().map(|(node, kind)| {
            let target = match node {
                NodeId::Module(name) => Target::Module(name),
                _ => node.as_file().map_or(Target::Other, Target::File),
            };
            let edge = match kind {
                EdgeKind::Import => Edge::Import,
                EdgeKind::Require => Edge::Require,
                _ => Edge::Other,
            };
            (target, edge)
        })))
    }
    fn imported_type(&self, file: &Path, name: &str) -> Option<(PathBuf, String)> {
        self.imported_type(file, name)
    }
    fn unique_call(&self, file: &Path, offset: u32) -> Option<(&Path, &CallableId)> {
        let sites = self.call_sites_in_file(file);
        let start = sites.partition_point(|site| site.offset < offset);
        let mut calls = sites[start..]
            .iter()
            .take_while(|site| site.offset == offset)
            .filter(|site| site.invocation == InvocationKind::Call);
        let site = calls.next()?;
        if calls.next().is_some() || self.failed_call_sources(site).next().is_some() {
            return None;
        }
        match site.target_node.as_deref()? {
            NodeId::Symbol {
                file,
                callable_id: Some(owner),
                ..
            } => Some((file, owner)),
            _ => None,
        }
    }
    fn local_calls(&self, file: &Path, visit: &mut dyn FnMut(u32, Option<CallableId>, CallableId)) {
        for site in self
            .call_sites_in_file(file)
            .iter()
            .filter(|site| site.invocation == InvocationKind::Call)
        {
            for target in site.targets() {
                if let Some(NodeId::Symbol {
                    file: producer,
                    callable_id: Some(owner),
                    ..
                }) = target.node
                {
                    if producer.as_ref() == file {
                        visit(site.offset, site.caller_id, *owner);
                    }
                }
            }
        }
    }
}
