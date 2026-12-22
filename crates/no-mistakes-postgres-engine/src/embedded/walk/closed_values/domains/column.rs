//! Project one domain binding into the expansion members its rows can still
//! reach. Guards dominating the call drop rows first; paired fields stay on
//! the same surviving row.
use super::{unwrap_ts_wrappers, Column, Domain, ScopeVisitor};
use oxc_ast::ast::{Expression, IdentifierReference};

impl ScopeVisitor<'_> {
    /// The domain identity and row key an identifier or member read projects,
    /// shared by member extraction and guard resolution so both always agree
    /// on which binding a name means.
    pub(in crate::embedded::walk) fn domain_target(
        &self,
        expr: &Expression<'_>,
    ) -> Option<(u32, String)> {
        self.domain_entry(expr)
            .map(|(domain, key)| (domain.id, key))
            .or_else(|| self.deferred_target(expr))
    }

    pub(in crate::embedded::walk) fn domain_targets(
        &self,
        expr: &Expression<'_>,
    ) -> Vec<(u32, String)> {
        let Some((id, field, scope)) = self.domain_subject(expr) else {
            return Vec::new();
        };
        let mut targets = Vec::new();
        for domain in self
            .domain_pair(scope, id.name.as_str(), id.span.start)
            .into_iter()
            .flatten()
        {
            if targets.first().is_none_or(|(id, _)| *id != domain.id) {
                if let Some((domain, key)) = project_field(domain, field) {
                    targets.push((domain.id, key));
                }
            }
        }
        if let Some(target) = self.deferred_target(expr) {
            targets.push(target);
        }
        targets
    }

    pub(super) fn complete_key_targets(
        &self,
        scope: usize,
        name: &str,
        position: u32,
    ) -> Vec<(u32, String)> {
        let mut targets = Vec::new();
        for domain in self
            .domain_pair(scope, name, position)
            .into_iter()
            .flatten()
            .filter(|domain| domain.rows.count == domain.rows.items.len())
        {
            if targets.first().is_none_or(|(id, _)| *id != domain.id) {
                targets.push((domain.id, domain.field.clone().unwrap_or_default()));
            }
        }
        targets
    }

    pub(in crate::embedded::walk) fn domain_column(&self, expr: &Expression<'_>) -> Option<Column> {
        let (domain, key) = self.domain_entry(expr)?;
        let rows = self.guarded_rows(domain);
        let count = if domain.rows.count == domain.rows.items.len() {
            rows.len()
        } else {
            domain.rows.count
        };
        let typed =
            domain.typed
                && !self.domains().domain_guards.iter().any(|guard| {
                    guard.runtime_proof && guard.domain == domain.id && guard.key == key
                });
        let (values, deferred) = match rows
            .iter()
            .map(|row| row.get(key.as_str()).cloned())
            .collect::<Option<Vec<_>>>()
        {
            Some(values) => (values, None),
            None => (
                Vec::new(),
                Some(
                    rows.iter()
                        .map(|row| row.deferred_parts(key.as_str()))
                        .collect::<Option<Vec<_>>>()?,
                ),
            ),
        };
        Some(Column {
            id: domain.id,
            count,
            values,
            deferred,
            allow_empty: !key.is_empty(),
            typed,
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
        survivors(&domain.rows.items, |row| {
            guards.iter().all(|guard| {
                row.deferred.contains_key(guard.key.as_str())
                    || guard.accepts(row.get(guard.key.as_str()))
            })
        })
    }

    pub(super) fn domain_entry(&self, expr: &Expression<'_>) -> Option<(&Domain, String)> {
        let (id, field, scope) = self.domain_subject(expr)?;
        let domain = self.active_domain(scope, id.name.as_str(), id.span.start)?;
        project_field(domain, field)
    }

    pub(super) fn domain_subject<'a, 'b>(
        &self,
        expr: &'a Expression<'b>,
    ) -> Option<(&'a IdentifierReference<'b>, Option<&'a str>, usize)> {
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
        let scope = self.domain_scope(id.name.as_str())?;
        Some((id, field, scope))
    }

    fn domain_pair(&self, scope: usize, name: &str, position: u32) -> [Option<&Domain>; 2] {
        [
            self.active_domain(scope, name, position),
            self.declared_domain(scope, name, position),
        ]
    }

    pub(super) fn declared_domain(
        &self,
        scope: usize,
        name: &str,
        position: u32,
    ) -> Option<&Domain> {
        self.domains()
            .frames
            .get(scope)?
            .get(name)
            .filter(|base| position >= base.after)
    }

    /// Guards, find predicates and reads must agree on the decision in force
    /// at this position. A nested function cannot inherit a positional proof.
    pub(super) fn active_domain(&self, scope: usize, name: &str, position: u32) -> Option<&Domain> {
        self.domains()
            .refinements
            .get(&scope)
            .and_then(|frame| frame.get(name))
            .filter(|entry| {
                entry.function_depth == self.function_scopes.len() && position >= entry.domain.after
            })
            .map(|entry| &entry.domain)
            .or_else(|| self.declared_domain(scope, name, position))
    }
}

fn project_field<'a>(domain: &'a Domain, field: Option<&str>) -> Option<(&'a Domain, String)> {
    if field.is_some() && domain.field.is_some() {
        return None;
    }
    let key = field.or(domain.field.as_deref()).unwrap_or("");
    Some((domain, key.to_owned()))
}

// Dead code is analyzed as if executed. If every row was excluded, preserve
// the whole domain, including for imports joined after the walk.
pub(super) fn survivors<T>(items: &[T], keep: impl Fn(&T) -> bool) -> Vec<&T> {
    let selected: Vec<_> = items.iter().filter(|item| keep(item)).collect();
    if selected.is_empty() {
        items.iter().collect()
    } else {
        selected
    }
}
