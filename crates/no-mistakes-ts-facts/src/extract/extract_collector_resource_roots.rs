use super::ImportCollector;

impl ImportCollector {
    pub(super) fn record_exported_resource_root(&mut self, name: &str) {
        if self.collect_resource_roots {
            self.exported_resource_roots.insert(name.to_string());
        }
    }

    pub(super) fn record_exported_resource_scope(&mut self, scope: String) {
        if self.collect_resource_roots {
            self.exported_resource_scopes.insert(scope);
        }
    }
}
