//! Arguments that only hand over a value, so no SQL can run with them.
//!
//! Bindings are tracked lexically so a local name or parameter never hides or
//! impersonates an import, a global constructor, or a collection.

use super::value_uses_prescan::PreScan;
use super::value_uses_scan::Scan;
use crate::fx::FxHashSet;
use oxc_ast::ast::{BindingPattern, FormalParameters, Program, TSType, TSTypeName};
use oxc_ast_visit::Visit;

pub(super) const ASSERT_MODULES: [&str; 5] = [
    "assert",
    "assert/strict",
    "node:assert",
    "node:assert/strict",
    "http-assert",
];
pub(super) const COLLECTIONS: [&str; 4] = ["Map", "Set", "WeakMap", "WeakSet"];
pub(super) const KEYED: [&str; 4] = ["get", "has", "set", "delete"];

const TYPED_COLLECTIONS: [&str; 6] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "ReadonlyMap",
    "ReadonlySet",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BindingKind {
    Assert,
    Collection,
    Shadowed,
}

pub(super) fn value_uses(
    program: &Program<'_>,
    errors: &mut FxHashSet<u32>,
) -> (FxHashSet<(u32, u32)>, FxHashSet<String>) {
    let prescan = PreScan::run(program);
    let mut scan = Scan::new(errors, &prescan.reassigned, &prescan.shadowed_types);
    scan.visit_program(program);
    scan.finish()
}

impl Scan<'_> {
    pub(super) fn lookup(&self, name: &str) -> Option<BindingKind> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    pub(super) fn bind(&mut self, name: String, kind: BindingKind) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, kind);
        }
    }

    pub(super) fn shadow_pattern(&mut self, pattern: &BindingPattern<'_>) {
        super::super::resolve::for_each_bound_name(pattern, &mut |name| {
            self.bind(name.to_owned(), BindingKind::Shadowed);
        });
    }

    pub(super) fn bind_params(&mut self, params: &FormalParameters<'_>) {
        for item in &params.items {
            let kind = match &item.pattern {
                BindingPattern::BindingIdentifier(id)
                    if !self.reassigned.contains(id.name.as_str())
                        && item
                            .type_annotation
                            .as_ref()
                            .is_some_and(|ann| self.is_collection_type(&ann.type_annotation)) =>
                {
                    BindingKind::Collection
                }
                _ => BindingKind::Shadowed,
            };
            super::super::resolve::for_each_bound_name(&item.pattern, &mut |name| {
                self.bind(name.to_owned(), kind);
            });
        }
        if let Some(rest) = &params.rest {
            self.shadow_pattern(&rest.rest.argument);
        }
    }

    fn is_collection_type(&self, ty: &TSType<'_>) -> bool {
        let TSType::TSTypeReference(reference) = ty else {
            return false;
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return false;
        };
        TYPED_COLLECTIONS.contains(&id.name.as_str())
            && self.lookup(id.name.as_str()).is_none()
            && !self.shadowed_types.contains(id.name.as_str())
    }

    pub(super) fn is_builtin_collection_new(&self, init: &oxc_ast::ast::Expression<'_>) -> bool {
        use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
        use oxc_ast::ast::Expression;
        matches!(
            unwrap_ts_wrappers(init),
            Expression::NewExpression(made)
                if matches!(
                    &made.callee,
                    Expression::Identifier(ctor)
                        if COLLECTIONS.contains(&ctor.name.as_str())
                            && self.lookup(ctor.name.as_str()).is_none()
                )
        )
    }

    pub(super) fn record_call_value_uses(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
        use oxc_ast::ast::Expression;
        use oxc_span::GetSpan;
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id)
                if self.lookup(id.name.as_str()) == Some(BindingKind::Assert) =>
            {
                for arg in &call.arguments {
                    if let Some(expr) = arg.as_expression() {
                        self.record_value_use((expr.span().start, expr.span().end));
                    }
                }
            }
            Expression::StaticMemberExpression(member) => {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) {
                    let prop = member.property.name.as_str();
                    match self.lookup(id.name.as_str()) {
                        Some(BindingKind::Assert) if prop == "ok" => {
                            for arg in &call.arguments {
                                if let Some(expr) = arg.as_expression() {
                                    self.record_value_use((expr.span().start, expr.span().end));
                                }
                            }
                        }
                        Some(BindingKind::Collection) if KEYED.contains(&prop) => {
                            if let Some(expr) =
                                call.arguments.first().and_then(|a| a.as_expression())
                            {
                                self.record_value_use((expr.span().start, expr.span().end));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
