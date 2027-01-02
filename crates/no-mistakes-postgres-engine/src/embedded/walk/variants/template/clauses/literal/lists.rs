//! The text of a function-local list that is only pushed to and joined
//! (`local_arrays` decides which lists qualify).
use super::super::super::super::super::ScopeVisitor;
use super::super::super::super::{bounded, combine, Recovered, ValueKind};
use super::{agrees, at_reference, clause, keep, tainted};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{
    BindingPattern, CallExpression, ConditionalExpression, Expression, VariableDeclarator,
};

impl ScopeVisitor<'_> {
    /// The alternatives of a list right after its declaration, joined.
    pub(in crate::embedded::walk::variants) fn declared_list(
        &self,
        declaration: &VariableDeclarator<'_>,
    ) -> Option<Vec<Recovered>> {
        let BindingPattern::BindingIdentifier(name) = &declaration.id else {
            return None;
        };
        let separator = self.arrays.separator(name.span)?;
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(declaration.init.as_ref()?)
        else {
            return None;
        };
        let line = byte_offset_to_line(self.source, name.span.start as usize);
        let items = array.elements.iter().map(|item| item.as_expression());
        self.with_items(vec![Recovered::empty(line)], items, separator, None)
    }

    /// Follows `filters.push('…')` the way `query.append('…')` is followed.
    pub(in crate::embedded::walk) fn push_to_list(&mut self, call: &CallExpression<'_>) {
        let Some(separator) = self.arrays.separator(call.span) else {
            return;
        };
        let Some(name) = receiver(call) else { return };
        let items = call.arguments.iter().map(|item| item.as_expression());
        let (versions, variants_limit) = crate::embedded::forms_limit::capture(|| {
            self.lookup(name)
                .map(|binding| {
                    if binding.variants_limit {
                        crate::embedded::forms_limit::note();
                    }
                    binding.variants
                })
                .and_then(|list| self.with_items(list?, items, separator, Some(call.span.start)))
        });
        self.set_variants(name, versions, variants_limit);
    }

    fn with_items<'e, 'a: 'e>(
        &self,
        mut versions: Vec<Recovered>,
        items: impl Iterator<Item = Option<&'e Expression<'a>>>,
        separator: &str,
        site: Option<u32>,
    ) -> Option<Vec<Recovered>> {
        // No finding reads this line: `joined` places the list's whole text,
        // separators included, on the line of the `join`.
        let mut between = Recovered::empty(1);
        between.sql = separator.to_owned();
        between.origins = vec![0; separator.len()];
        for item in items {
            let item = item?;
            let mut values = self.recover_over_paths(|path| clause(self, item, 8, path))?;
            // An empty text means "no items yet", so an item cannot be empty.
            if values
                .iter()
                .any(|value| value.sql.is_empty() || tainted(&value.sql))
            {
                return None;
            }
            for value in &mut values {
                value.value = ValueKind::Sql;
            }
            if let Some(site) = site {
                self.mark_append(&mut values, site);
            }
            for version in versions.iter_mut().filter(|list| !list.sql.is_empty()) {
                version.append_sql(&between);
            }
            versions = combine(versions, values)?;
        }
        Some(versions)
    }
}

/// `filters.join(' AND ')` as one clause. A list that can still be empty here
/// leaves its other versions, marked as not being all of them.
pub(in crate::embedded::walk::variants) fn joined(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    call: &CallExpression<'_>,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    if !visitor.arrays.is_join(call.span) {
        return None;
    }
    let mut versions = keep(visitor.lookup(receiver(call)?)?.variants?, constraints)?;
    let total = versions.len();
    versions.retain(|version| !version.sql.is_empty());
    let can_be_empty =
        versions.len() < total && !visitor.arrays.nonempty_joins.contains(&call.span);
    for version in &mut versions {
        // An omitted empty join contributes no relation or key. Keep
        // earlier caps and loop uncertainty, even when empty is possible.
        if can_be_empty && !version.variants_truncated {
            version.lookup.disjoint = true;
            version.lookup.source_free = true;
        }
        version.variants_truncated |= can_be_empty;
        version.enumerated = true;
        // Text after the join belongs to the template, not to the last push.
        version.first_append_offset = None;
    }
    (!versions.is_empty()).then(|| at_reference(visitor, expr, versions))
}

/// `filters.length ? `WHERE ${filters.join(' AND ')}` : ''`: each version of
/// the list decides the test. `None` when it is another test.
pub(super) fn by_length(
    visitor: &ScopeVisitor<'_>,
    branch: &ConditionalExpression<'_>,
    depth: u8,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    let tests = visitor.list_length_test(&branch.test, 1)?;
    let mut found = Vec::new();
    for test in tests.into_iter().filter(|test| agrees(test, constraints)) {
        let arm = if test.truth() {
            &branch.consequent
        } else {
            &branch.alternate
        };
        let mut path = constraints.to_vec();
        path.extend(&test.choices);
        for mut value in clause(visitor, arm, depth - 1, &path)? {
            value.choices.extend(&test.choices);
            found.push(value);
        }
    }
    bounded(found)
}

fn receiver<'e>(call: &'e CallExpression<'_>) -> Option<&'e str> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let Expression::Identifier(name) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    Some(name.name.as_str())
}
