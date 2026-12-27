use super::CheckFactMap;
use std::sync::Arc;

impl CheckFactMap {
    /// Only for a terminal graph stage on an owned request. Keep all value flow,
    /// calls (including eager require), bindings and SQL projection inputs. A
    /// shared file or TS payload may still serve another view, so never copy it
    /// just to release fields.
    pub(crate) fn release_before_postgres(&mut self) {
        let warnings = !self.postgres_executor_warning_scans.is_empty();
        for file in self.ts.values_mut().filter_map(Arc::get_mut) {
            file.react = None;
            file.react_usages = None;
            file.server_route_client_boundary = None;
            file.symbols = None;
            file.legacy_symbols = None;
            file.production_imports = None;
            let Some(ts) = Arc::get_mut(&mut file.ts) else {
                continue;
            };
            ts.symbol_references = Default::default();
            ts.erased_references = Vec::new();
            ts.per_item_calls = Vec::new();
            ts.call_owners = Vec::new();
            ts.module_reads = Vec::new();
            ts.symbols = None;
            ts.cross_module = None;
            // Executor warnings still inspect the module's import bindings
            // and call sites during finalization, but never argument provenance.
            if !warnings {
                ts.module_bindings = None;
                ts.call_sites = Vec::new();
            } else if let Some(module) = ts.module_bindings.as_mut().and_then(Arc::get_mut) {
                module.call_arguments = None;
                module.path_provenance = None;
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
