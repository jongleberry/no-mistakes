use super::{unwrap_ts_wrappers, Expression, Origin, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn parameter_path(
        &self,
        receiver: &Expression<'_>,
    ) -> Option<(u32, Vec<String>)> {
        let mut path = Vec::new();
        let mut root = unwrap_ts_wrappers(receiver);
        loop {
            root = match root {
                Expression::StaticMemberExpression(member) => {
                    path.push(member.property.name.to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                Expression::ComputedMemberExpression(member) => {
                    let Expression::StringLiteral(key) = unwrap_ts_wrappers(&member.expression)
                    else {
                        return None;
                    };
                    path.push(no_mistakes_ts_facts::ast::js_literal(key).to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                _ => break,
            };
        }
        let Expression::Identifier(id) = root else {
            return None;
        };
        let identity = self
            .binding(id.name.as_str())
            .and_then(|binding| binding.value_identity)?;
        path.reverse();
        Some((identity.get() - 1, path))
    }

    pub(super) fn member_origins(&self, receiver: &Expression<'_>) -> Vec<Origin> {
        let mut origins = self.receiver_origins(receiver);
        if origins.is_empty() && !self.executor_options.executor_type_names.is_empty() {
            if let Some((start, path)) = self.parameter_path(receiver) {
                if self.scoped.parameters.contains(start) {
                    origins.push(Origin::Binding(start, format!("\0{path:?}")));
                }
            }
        }
        origins
    }
}

// Replacing a property affects all descendants. Keep these keys separate from
// receiver escapes so changing c.context.query does not revoke c.context.db.
fn property(start: u32, parent: &[String], key: Option<&str>) -> Origin {
    Origin::Binding(start, format!("\0property{parent:?}{key:?}"))
}

fn dependencies(start: u32, path: &[String]) -> impl Iterator<Item = Origin> + '_ {
    path.iter().enumerate().flat_map(move |(index, key)| {
        let parent = &path[..index];
        // An unknown computed key could replace any child of this parent.
        [
            property(start, parent, Some(key)),
            property(start, parent, None),
        ]
    })
}

impl ScopeVisitor<'_> {
    fn tracked_parameter(&self, receiver: &Expression<'_>) -> Option<(u32, Vec<String>)> {
        if self.executor_options.executor_type_names.is_empty() {
            return None;
        }
        self.parameter_path(receiver)
            .filter(|(start, _)| self.scoped.parameters.contains(*start))
    }

    pub(super) fn add_property_dependencies(
        &self,
        receiver: &Expression<'_>,
        origins: &mut Vec<Origin>,
    ) {
        if let Some((start, path)) = self.tracked_parameter(receiver) {
            origins.extend(dependencies(start, &path));
        }
    }

    pub(in crate::embedded::walk) fn parameter_replaced(
        &self,
        start: u32,
        path: &[String],
    ) -> bool {
        dependencies(start, path).any(|key| self.member_query_proof.escapes.contains_key(&key))
    }

    pub(in crate::embedded::walk) fn revoke_parameter_property(
        &mut self,
        receiver: &Expression<'_>,
        member: &oxc_ast::ast::MemberExpression<'_>,
    ) {
        if let Some((start, path)) = self.tracked_parameter(receiver) {
            let key = member.static_property_name().and_then(|name| name.as_str());
            self.record_escapes(
                [property(start, &path, key)],
                super::EscapeKind::MemberWrite,
            );
        }
    }
}
