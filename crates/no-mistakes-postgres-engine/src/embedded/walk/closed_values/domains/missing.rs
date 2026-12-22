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
        let (id, is_member) = match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) else {
                    return None;
                };
                (id, true)
            }
            _ => return None,
        };
        let name = id.name.as_str();
        if let Some(reason) = self
            .domains()
            .missing
            .get(self.domain_scope(name)?)
            .and_then(|frame| frame.get(name))
            .cloned()
        {
            return Some(reason);
        }
        let (domain, key) = self.domain_entry(expr)?;
        let why = domain.rows.opaque_fields.get(&key)?;
        let array = domain.rows.array_name.as_deref()?;
        let base = format!("{array} is not a closed set: {why}");
        Some(if is_member {
            base
        } else {
            format!("cannot resolve {name} because {base}")
        })
    }
}
