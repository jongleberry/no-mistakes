use super::{unwrap_ts_wrappers, Expression, Uses};
impl Uses {
    pub(super) fn allow_guard(&mut self, e: &Expression<'_>) {
        match unwrap_ts_wrappers(e) {
            Expression::StaticMemberExpression(m) if !m.optional => self.allow_field(&m.object),
            other => self.allow_field(other),
        }
    }
    pub(super) fn allow_field(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.field_reads.insert(id.span.start);
        }
    }
    pub(super) fn allow(&mut self, e: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(e) {
            self.safe.insert(id.span.start);
        }
    }
}
