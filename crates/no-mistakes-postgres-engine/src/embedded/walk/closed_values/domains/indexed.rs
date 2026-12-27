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
        let Expression::Identifier(position) = &member.expression else {
            return false;
        };
        if member.optional || !matches!(self.local_value(&position.name), Some(Local::Number)) {
            return false;
        }
        let Some(range) = self.domains().guards.get(&id.span.start).cloned() else {
            return false;
        };
        let direct = match &member.object {
            Expression::Identifier(tuple) => Some(tuple),
            _ => None,
        };
        let rows = if let Some(tuple) = direct {
            self.array_rows(&tuple.name)
        } else {
            self.indexed_rows(id, &member.object)
        };
        if let Some(rows) = rows {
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
        let Some(tuple) = direct else { return false };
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

impl ScopeVisitor<'_> {
    fn indexed_rows(
        &self,
        id: &BindingIdentifier<'_>,
        expr: &Expression<'_>,
    ) -> Option<std::sync::Arc<super::Rows>> {
        use super::derived::{self, Ctx, Vals};
        if !self.domains().stable_locals.contains(&id.span.start) {
            return None;
        }
        let root = derived::chain_root(expr)?;
        let Local::Array(values) = self.local_value(&root.name)? else {
            return None;
        };
        let mut vals = Vals::default();
        vals.insert(root.name.to_string(), values.clone());
        let ctx = Ctx::new(&vals, self.source).with_object_shadowed(true);
        let items = derived::expression_values(expr, &ctx).ok()?;
        if ctx.had_opaque() {
            return None;
        }
        Some(std::sync::Arc::new(derived::rows(&items, None)?))
    }
}
