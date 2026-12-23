//! `map` hands its callback the array, so `copy.map(callback).join()` only reads
//! the copy when `callback` takes the item alone.
use super::{unwrap_ts_wrappers, Expression, Statement};
use crate::embedded::walk::resolve::for_each_bound_name;
use crate::fx::FxHashMap;
use oxc_ast::{
    ast::{ArrowFunctionExpression, BindingPattern, ForStatementLeft, FormalParameters},
    AstKind,
};
use oxc_span::Span;

pub(super) fn takes_one(arrow: &ArrowFunctionExpression<'_>) -> bool {
    arrow.params.items.len() == 1 && arrow.params.rest.is_none()
}

/// Named callbacks, decided once every binding has been seen.
#[derive(Default)]
pub(super) struct Callbacks {
    pub(super) calls: Vec<(String, u32, String)>,
    /// Each binding's scope, and whether it is a one-parameter `const` arrow.
    bindings: FxHashMap<String, Vec<(Span, bool)>>,
}

impl Callbacks {
    pub(super) fn enter(&mut self, node: AstKind<'_>) {
        match node {
            AstKind::Program(p) => self.statements(&p.body, p.span),
            AstKind::BlockStatement(b) => self.statements(&b.body, b.span),
            AstKind::FunctionBody(b) => self.statements(&b.statements, b.span),
            AstKind::SwitchStatement(s) => {
                for case in &s.cases {
                    self.statements(&case.consequent, s.span);
                }
            }
            AstKind::Function(f) => self.parameters(&f.params, f.span),
            AstKind::ArrowFunctionExpression(f) => self.parameters(&f.params, f.span),
            AstKind::CatchClause(c) => {
                if let Some(param) = &c.param {
                    self.binding(&param.pattern, c.span, false);
                }
            }
            AstKind::ForOfStatement(f) => self.loop_left(&f.left, f.span),
            AstKind::ForInStatement(f) => self.loop_left(&f.left, f.span),
            _ => {}
        }
    }

    fn binding(&mut self, pattern: &BindingPattern<'_>, scope: Span, arrow: bool) {
        for_each_bound_name(pattern, &mut |name| {
            let entry = self.bindings.entry(name.to_owned()).or_default();
            entry.push((scope, arrow));
        });
    }

    fn loop_left(&mut self, left: &ForStatementLeft<'_>, scope: Span) {
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            for item in &decl.declarations {
                self.binding(&item.id, scope, false);
            }
        }
    }

    fn parameters(&mut self, params: &FormalParameters<'_>, scope: Span) {
        for param in &params.items {
            self.binding(&param.pattern, scope, false);
        }
        if let Some(rest) = &params.rest {
            self.binding(&rest.rest.argument, scope, false);
        }
    }

    fn statements(&mut self, body: &[Statement<'_>], scope: Span) {
        for statement in body {
            match statement {
                Statement::VariableDeclaration(decl) => {
                    for d in &decl.declarations {
                        let arrow = decl.kind.is_const()
                            && matches!(d.init.as_ref().map(unwrap_ts_wrappers),
                                Some(Expression::ArrowFunctionExpression(a)) if takes_one(a));
                        self.binding(&d.id, scope, arrow);
                    }
                }
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        let entry = self.bindings.entry(id.name.to_string()).or_default();
                        entry.push((scope, false));
                    }
                }
                _ => {}
            }
        }
    }

    /// The copy reads whose nearest binding of the callback is such an arrow.
    pub(super) fn reads(&self) -> impl Iterator<Item = (&str, u32)> {
        self.calls
            .iter()
            .filter(|(_, start, callback)| self.is_arrow(callback, *start))
            .map(|(copy, start, _)| (copy.as_str(), *start))
    }

    fn is_arrow(&self, name: &str, at: u32) -> bool {
        self.bindings.get(name).is_some_and(|bindings| {
            bindings
                .iter()
                .filter(|(scope, _)| scope.start <= at && at < scope.end)
                .min_by_key(|(scope, arrow)| (scope.end - scope.start, *arrow))
                .is_some_and(|(_, arrow)| *arrow)
        })
    }
}
