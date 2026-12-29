use super::super::yields_fragment;
use super::{unwrap_ts_wrappers, Collector, Expression, Key};
impl Collector<'_, '_> {
    pub(super) fn record(&mut self, key: Key, init: &Expression<'_>) {
        if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) {
            return self.record_properties(&key, object, false);
        }
        self.record_sources(&key, init);
        let mut dependencies = Vec::new();
        // Shadowing is intentionally unknown in this file-wide projection.
        let direct = yields_fragment(init, &mut |_| false, self.tags, &mut |read| {
            dependencies.push(self.bindings.key(read));
            false
        });
        if direct {
            self.bindings.keys.insert(key);
        } else {
            for dependency in dependencies {
                self.dependents
                    .entry(dependency)
                    .or_default()
                    .push(key.clone());
            }
        }
    }
}
