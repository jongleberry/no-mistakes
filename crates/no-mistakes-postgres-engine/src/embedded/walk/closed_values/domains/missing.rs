//! Why a binding that should be a closed set is not one.
use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(super) fn missing_domain(&mut self, name: &str, reason: String) {
        if let Some(frame) = self.literal_objects.closed.domains.missing.last_mut() {
            frame.insert(name.to_owned(), reason);
        }
    }
    pub(in crate::embedded::walk) fn missing_identifier(
        &self,
        expr: &Expression<'_>,
    ) -> Option<String> {
        let id = match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => id,
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) else {
                    return None;
                };
                id
            }
            _ => return None,
        };
        let name = id.name.as_str();
        self.domains()
            .missing
            .get(self.domain_scope(name)?)?
            .get(name)
            .cloned()
    }
}
