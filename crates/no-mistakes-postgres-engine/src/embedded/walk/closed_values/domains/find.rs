use super::{
    unwrap_ts_wrappers, Arc, BinaryOperator, BindingPattern, CallExpression, Domain, Expression,
    Row, Rows, ScopeVisitor, Statement, UnaryOperator, VariableDeclarator,
};
use no_mistakes_ts_facts::ast::js_literal;
type FindShape<'a> = ((u32, u32), &'a str, &'a str, Option<String>);
pub(super) fn shape<'a, 'b>(
    c: &'a CallExpression<'b>,
    resolve: impl FnOnce(&str) -> Option<String>,
) -> Option<FindShape<'a>> {
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&c.callee) else {
        return None;
    };
    if m.optional || c.optional || m.property.name != "find" {
        return None;
    }
    let [arg] = c.arguments.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(f) = arg.as_expression()? else {
        return None;
    };
    let [param] = f.params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    let Expression::StaticMemberExpression(field) = unwrap_ts_wrappers(&b.left) else {
        return None;
    };
    let Expression::Identifier(obj) = unwrap_ts_wrappers(&field.object) else {
        return None;
    };
    if f.r#async || obj.name != id.name || b.operator != BinaryOperator::StrictEquality {
        return None;
    }
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    Some((
        (xs.span.start, obj.span.start),
        xs.name.as_str(),
        field.property.name.as_str(),
        match &b.right {
            Expression::StringLiteral(key) => Some(js_literal(key).into_owned()),
            Expression::Identifier(key) if key.name != id.name => resolve(key.name.as_str()),
            Expression::Identifier(_) => None,
            _ => return None,
        },
    ))
}

pub(super) fn guard(first: &Statement<'_>, second: &Statement<'_>) -> Option<(u32, u32, u32)> {
    let Statement::VariableDeclaration(decl) = first else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return None;
    };
    let Statement::IfStatement(test) = second else {
        return None;
    };
    let Expression::UnaryExpression(u) = unwrap_ts_wrappers(&test.test) else {
        return None;
    };
    let Expression::Identifier(check) = unwrap_ts_wrappers(&u.argument) else {
        return None;
    };
    if u.operator != UnaryOperator::LogicalNot || id.name != check.name || test.alternate.is_some()
    {
        return None;
    }
    let exit = match &test.consequent {
        Statement::BlockStatement(b) => b.body.first()?,
        s => s,
    };
    matches!(
        exit,
        Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::ContinueStatement(_)
    )
    .then_some((id.span.start, check.span.start, test.span.end))
}

/// The identifier a find compares against: `voteTable` in `c.table === voteTable`.
fn key_name<'a>(call: &'a CallExpression<'_>) -> Option<&'a str> {
    let Expression::ArrowFunctionExpression(f) = call.arguments.first()?.as_expression()? else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    match &b.right {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_domain_local(&mut self, d: &VariableDeclarator<'_>) {
        if !self.declaring_const {
            return;
        }
        if let Some(row) = super::uses::destructured_row(d) {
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
        if let Some(ty) = &d.type_annotation {
            if let Some(Expression::StringLiteral(value)) = d.init.as_ref().map(unwrap_ts_wrappers)
            {
                let row = Row::from_iter([(String::new(), js_literal(value).into_owned())]);
                self.domain_bind(
                    id.name.as_str(),
                    Domain {
                        id: id.span.start,
                        rows: Arc::new(Rows {
                            items: vec![row],
                            count: 1,
                        }),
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
        let Some(Expression::CallExpression(c)) = d.init.as_ref().map(unwrap_ts_wrappers) else {
            return;
        };
        let Some((_, xs, field, key)) = shape(c, |name| {
            let binding = self.lookup(name)?;
            self.scalar_literals.get(&binding.value_identity?)?;
            binding.sql
        }) else {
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
            let reason = self.unclosed(xs);
            self.missing_domain(id.name.as_str(), reason);
            return;
        };
        if rows.items.iter().all(|row| row.contains_key(field)) {
            // Only the first match for each key can ever be returned.
            let rows = if rows.count == rows.items.len() {
                let mut seen = std::collections::BTreeSet::new();
                let items: Vec<_> = rows
                    .items
                    .iter()
                    .filter(|row| {
                        let value = &row[field];
                        key.as_ref().is_none_or(|k| k == value) && seen.insert(value)
                    })
                    .cloned()
                    .collect();
                if items.is_empty() {
                    return;
                }
                Arc::new(Rows {
                    count: items.len(),
                    items,
                })
            } else {
                rows
            };
            // Past the guard the key equals this field of the found row, member
            // by member, unless something assigns the key.
            let key_scope = key_name(c)
                .filter(|key| !self.domains().reassigned.contains(*key))
                .and_then(|key| Some((key, self.domain_scope(key)?)))
                // The guard only covers what follows it in the block it sits in.
                .filter(|(_, scope)| *scope + 1 == self.scopes.len());
            if let Some((key, scope)) = key_scope {
                let alias = Domain {
                    id: id.span.start,
                    rows: rows.clone(),
                    field: Some(field.to_owned()),
                    typed: false,
                    after,
                };
                let depth = self.function_scopes.len();
                let domains = &mut self.literal_objects.closed.domains;
                let slot = (scope, key.to_owned());
                if domains.alias_depths.contains_key(&slot) {
                    // Two finds on one key pair it with neither result alone.
                    domains.alias_depths.remove(&slot);
                    domains.frames[scope].remove(key);
                    domains.reassigned.insert(key.to_owned());
                } else if let Some(frame) = domains.frames.get_mut(scope) {
                    // A typed parameter already has its own domain: keep it.
                    if !frame.contains_key(key) {
                        domains.alias_depths.insert(slot, depth);
                        frame.insert(key.to_owned(), alias);
                    }
                }
            }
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
