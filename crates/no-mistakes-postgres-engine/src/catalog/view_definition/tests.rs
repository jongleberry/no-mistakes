use super::{Arc, PreparedView, Query};

impl PreparedView {
    pub(in crate::catalog) fn cached_query(&self) -> Option<&Arc<Query>> {
        self.query.get()?.as_ref().ok()
    }
}
