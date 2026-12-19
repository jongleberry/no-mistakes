//! Project one domain binding into the expansion members its rows can still
//! reach. Guards dominating the call drop rows first; paired fields stay on
//! the same surviving row.
use super::{unwrap_ts_wrappers, Column, Domain, ScopeVisitor};
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    /// The domain identity and row key an identifier or member read projects,
    /// shared by member extraction and guard resolution so both always agree
    /// on which binding a name means.
    pub(in crate::embedded::walk) fn domain_target(
        &self,
        expr: &Expression<'_>,
    ) -> Option<(u32, String)> {
        let (domain, key) = self.domain_entry(expr)?;
        Some((domain.id, key))
    }

    pub(in crate::embedded::walk) fn domain_column(&self, expr: &Expression<'_>) -> Option<Column> {
        let (domain, key) = self.domain_entry(expr)?;
        let rows = self.guarded_rows(domain);
        Some(Column {
            id: domain.id,
            count: if domain.rows.count == domain.rows.items.len() {
                rows.len()
            } else {
                domain.rows.count
            },
            values: rows
                .into_iter()
                .map(|row| row.get(key.as_str()).cloned())
                .collect::<Option<_>>()?,
            typed: domain.typed
                && !self.domains().domain_guards.iter().any(|guard| {
                    guard.runtime_proof && guard.domain == domain.id && guard.key == key
                }),
        })
    }

    pub(super) fn guarded_rows<'a>(&self, domain: &'a Domain) -> Vec<&'a super::Row> {
        let complete = domain.rows.count == domain.rows.items.len();
        let guards = self
            .domains()
            .domain_guards
            .iter()
            .filter(|guard| guard.domain == domain.id)
            .collect::<Vec<_>>();
        if guards.is_empty() || !complete {
            return domain.rows.items.iter().collect();
        }
        let rows = domain
            .rows
            .items
            .iter()
            .filter(|row| {
                guards.iter().all(|guard| {
                    let matched = row
                        .get(guard.key.as_str())
                        .is_some_and(|value| guard.literals.contains(value));
                    matched == guard.include
                })
            })
            .collect::<Vec<_>>();
        // An empty survivor set means dead code or imprecise exclusions, and
        // dead code is otherwise analyzed as-if-executed: keep every row
        // rather than proving a hole the recall rules cannot support.
        if rows.is_empty() {
            domain.rows.items.iter().collect()
        } else {
            rows
        }
    }

    fn domain_entry(&self, expr: &Expression<'_>) -> Option<(&Domain, String)> {
        let (id, field) = match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => (id, None),
            Expression::StaticMemberExpression(m) if !m.optional => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) else {
                    return None;
                };
                (id, Some(m.property.name.as_str()))
            }
            _ => return None,
        };
        let name = id.name.as_str();
        let scope = self.domain_scope(name)?;
        let domain = self.active_domain(scope, name, id.span.start)?;
        if field.is_some() && domain.field.is_some() {
            return None;
        }
        let key = field.or(domain.field.as_deref()).unwrap_or("");
        Some((domain, key.to_owned()))
    }

    /// Guards, find predicates and reads must agree on the decision in force
    /// at this position. A nested function cannot inherit a positional proof.
    pub(super) fn active_domain(&self, scope: usize, name: &str, position: u32) -> Option<&Domain> {
        let domains = self.domains();
        domains
            .refinements
            .get(&scope)
            .and_then(|frame| frame.get(name))
            .filter(|entry| {
                entry.function_depth == self.function_scopes.len() && position >= entry.domain.after
            })
            .map(|entry| &entry.domain)
            .or_else(|| {
                domains
                    .frames
                    .get(scope)?
                    .get(name)
                    .filter(|base| position >= base.after)
            })
    }
}
