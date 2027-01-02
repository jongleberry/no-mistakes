impl DepGraph {
    /// Resolve an exported root through the canonical export resolution built
    /// alongside call edges. This is populated for every exported spelling,
    /// including exports with no inbound call site.
    pub fn resolve_exported_callable_root(
        &self,
        file: &std::path::Path,
        symbol: &str,
    ) -> Option<Vec<NodeId>> {
        let file = crate::codebase::ts_resolver::normalize_path(file);
        let resolution = self
            .callable_export_resolutions
            .get(file.as_path())?
            .get(symbol)?;
        match resolution {
            ExportedCallableResolution::Callable(target_file, target_scope, callable_id) => self
                .unique_callable_node(target_file, target_scope, *callable_id)
                .map(|target| vec![target]),
            ExportedCallableResolution::Absent => None,
            ExportedCallableResolution::ExternalModuleExport(_, _)
            | ExportedCallableResolution::Value(_, _)
            | ExportedCallableResolution::Namespace(_)
            | ExportedCallableResolution::ExternalNamespace(_)
            | ExportedCallableResolution::Ambiguous(_) | ExportedCallableResolution::Unknown => Some(Vec::new()),
        }
    }

    pub fn resolve_exported_value_binding(
        &self,
        file: &std::path::Path,
        symbol: &str,
    ) -> Option<(&std::path::Path, &str)> {
        let file = crate::codebase::ts_resolver::normalize_path(file);
        match self
            .callable_export_resolutions
            .get(file.as_path())?
            .get(symbol)?
        {
            ExportedCallableResolution::Value(target_file, local) => {
                Some((target_file.as_path(), local.as_str()))
            }
            _ => None,
        }
    }

    fn unique_callable_node(
        &self,
        file: &std::path::Path,
        symbol: &str,
        callable_id: Option<crate::codebase::dependencies::extract::CallableId>,
    ) -> Option<NodeId> {
        let matches = self
            .callable_nodes_by_file
            .get(file)
            .into_iter()
            .flat_map(|range| &self.callable_nodes[range.clone()])
            .filter(|candidate| {
                matches!(
                    candidate,
                    NodeId::Symbol {
                        symbol: candidate_symbol,
                        callable_id: candidate_id,
                        ..
                    } if candidate_symbol.as_ref() == symbol
                        && callable_id.is_none_or(|id| *candidate_id == Some(id))
                )
            })
            .cloned();
        let mut matches = matches;
        let node = matches.next()?;
        matches.next().is_none().then_some(node)
    }
}
