use super::super::{
    unwrap_ts_wrappers, uses::destructured_row, Arc, Domain, Expression, Row, Rows, ScopeVisitor,
};
use super::shape;
use oxc_ast::ast::{BindingPattern, VariableDeclarator};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_domain_local(&mut self, d: &VariableDeclarator<'_>) {
        if !self.declaring_const {
            return;
        }
        if let Some(row) = destructured_row(d) {
            let name = row.name.as_str();
            if let Some(domain) = self
                .domain_scope(name)
                .and_then(|scope| self.domains().frames.get(scope)?.get(name))
                .filter(|domain| {
                    domain.after != 0 && row.span.start >= domain.after && domain.field.is_none()
                })
            {
                // The fields belong to one guarded find result. Keep its
                // decision id so table and column cannot vary independently.
                self.bind_row_pattern(&d.id, domain.clone());
            }
            return;
        }
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            return;
        };
        if let Some(Expression::StringLiteral(value)) = d.init.as_ref().map(unwrap_ts_wrappers) {
            if let (Some(identity), Some(text)) = (
                self.lookup(id.name.as_str())
                    .and_then(|binding| binding.value_identity),
                value.value.as_str(),
            ) {
                self.literal_objects
                    .closed
                    .domains
                    .const_strings
                    .insert(identity, text.to_owned());
            }
        }
        if let Some(ty) = &d.type_annotation {
            if let Some(Expression::StringLiteral(value)) = d.init.as_ref().map(unwrap_ts_wrappers)
            {
                let Some(text) = value.value.as_str() else {
                    return;
                };
                let row = Row::from_iter([(String::new(), text.to_owned())]);
                let rows = Arc::new(Rows::plain(vec![row], 1));
                self.domain_bind(
                    id.name.as_str(),
                    Domain {
                        id: id.span.start,
                        rows,
                        field: None,
                        typed: false,
                        after: 0,
                    },
                );
            } else {
                self.bind_typed(id, &ty.type_annotation);
            }
            return;
        }
        if let Some(Expression::ConditionalExpression(c)) = d.init.as_ref().map(unwrap_ts_wrappers)
        {
            self.bind_choice(id, c);
            return;
        }
        if let Some(Expression::ComputedMemberExpression(member)) =
            d.init.as_ref().map(unwrap_ts_wrappers)
        {
            self.defer_keyed(id, member);
            return;
        }
        let Some(Expression::CallExpression(c)) = d.init.as_ref().map(unwrap_ts_wrappers) else {
            return;
        };
        let Some((_, xs, field, key)) = shape(
            c,
            |name| {
                let binding = self.lookup(name)?;
                self.domains()
                    .const_strings
                    .get(&binding.value_identity?)
                    .cloned()
            },
            |c, keys| self.alternatives(c, keys),
        ) else {
            return;
        };
        let Some(&after) = self.domains().guards.get(&id.span.start) else {
            self.missing_domain(
                id.name.as_str(),
                format!(
                    "{}.find may return undefined before {} is used",
                    xs, id.name
                ),
            );
            return;
        };
        let Some(rows) = self.array_rows(xs) else {
            self.defer_find(id, xs, field, key, after);
            let reason = format!("cannot resolve {} because {}", id.name, self.unclosed(xs));
            self.missing_domain(id.name.as_str(), reason);
            return;
        };
        if rows.items.iter().all(|row| row.has_field(field)) {
            // When any row defers the lookup key (imported const), keep all rows
            // including potential duplicates as a sound over-approximation.
            let has_deferred = rows
                .items
                .iter()
                .any(|row| row.deferred.contains_key(field));
            // Only the first match for each key can ever be returned.
            let rows = if rows.count == rows.items.len() && !has_deferred {
                let mut seen = std::collections::BTreeSet::new();
                let items: Vec<_> = rows
                    .items
                    .iter()
                    .filter(|row| {
                        let value = &row[field];
                        key.as_ref().is_none_or(|k| k.contains(value)) && seen.insert(value)
                    })
                    .cloned()
                    .collect();
                if items.is_empty() {
                    return;
                }
                Arc::new(rows.filtered(items))
            } else {
                rows
            };
            let aliased = self.bind_key_alias(c, id, &rows, field, after);
            let rows = aliased.unwrap_or(rows);
            self.domain_bind(
                id.name.as_str(),
                Domain {
                    id: id.span.start,
                    rows,
                    field: None,
                    typed: false,
                    after,
                },
            );
        }
    }
}
