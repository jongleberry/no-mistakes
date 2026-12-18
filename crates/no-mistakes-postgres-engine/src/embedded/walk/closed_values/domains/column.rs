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
        let values = |rows: Vec<&super::Row>| {
            rows.iter()
                .map(|row| row.get(key.as_str()).cloned())
                .collect::<Option<Vec<_>>>()
        };
        let complete = domain.rows.count == domain.rows.items.len();
        let guards = self
            .domains()
            .domain_guards
            .iter()
            .filter(|guard| guard.domain == domain.id)
            .collect::<Vec<_>>();
        if guards.is_empty() || !complete {
            return Some(Column {
                id: domain.id,
                count: domain.rows.count,
                values: values(domain.rows.items.iter().collect())?,
                typed: domain.typed,
            });
        }
        let rows = domain
            .rows
            .items
            .iter()
            .filter(|row| {
                guards.iter().all(|guard| {
                    let matched = row
                        .get(guard.key.as_str())
                        .is_some_and(|value| *value == guard.literal);
                    matched == guard.include
                })
            })
            .collect::<Vec<_>>();
        // An empty survivor set means dead code or imprecise exclusions, and
        // dead code is otherwise analyzed as-if-executed: keep every row
        // rather than proving a hole the recall rules cannot support.
        if rows.is_empty() {
            return Some(Column {
                id: domain.id,
                count: domain.rows.count,
                values: values(domain.rows.items.iter().collect())?,
                typed: domain.typed,
            });
        }
        Some(Column {
            id: domain.id,
            count: rows.len(),
            values: values(rows)?,
            typed: domain.typed,
        })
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
        let base = self.domains().frames.get(scope)?.get(name);
        let refinement = self
            .domains()
            .refinements
            .get(&scope)
            .and_then(|frame| frame.get(name))
            .filter(|refinement| {
                id.span.start >= refinement.domain.after
                    && refinement.function_depth == self.function_scopes.len()
            });
        let domain = match (refinement, base) {
            (Some(refinement), _) => &refinement.domain,
            (None, Some(domain)) => domain,
            (None, None) => return None,
        };
        if refinement.is_none() && id.span.start < domain.after {
            return None;
        }
        if field.is_some() && domain.field.is_some() {
            return None;
        }
        let key = field.or(domain.field.as_deref()).unwrap_or("");
        Some((domain, key.to_owned()))
    }
}
