//! `const row = tuple[position]` with a `number` position: any one member, or
//! `undefined`, which a guard must exclude.
use super::deferred::List;
use super::imported::ImportKind;
use super::pending_find::Find;
use super::subsets::Local;
use super::{BindingIdentifier, Domain, Expression, ScopeVisitor};
use oxc_ast::ast::ComputedMemberExpression;

impl ScopeVisitor<'_> {
    /// `false` when the index is not a `number` into a guarded tuple.
    pub(super) fn bind_index(
        &mut self,
        id: &BindingIdentifier<'_>,
        member: &ComputedMemberExpression<'_>,
    ) -> bool {
        let (Expression::Identifier(tuple), Expression::Identifier(position)) =
            (&member.object, &member.expression)
        else {
            return false;
        };
        if member.optional || !matches!(self.local_value(&position.name), Some(Local::Number)) {
            return false;
        }
        let Some(range) = self.domains().guards.get(&id.span.start).cloned() else {
            return false;
        };
        if let Some(rows) = self.array_rows(&tuple.name) {
            if rows.count == rows.items.len() {
                self.domain_bind(
                    id.name.as_str(),
                    Domain {
                        id: id.span.start,
                        rows,
                        field: None,
                        typed: false,
                        after: range.start,
                        until: range.end,
                    },
                );
            }
            return true;
        }
        let Some(list) = self.imported_list(&tuple.name) else {
            return false;
        };
        self.defer_row(
            id,
            List {
                kind: ImportKind::Find,
                find: Some(Find::keyed(range)),
                ..list
            },
        );
        true
    }
}
