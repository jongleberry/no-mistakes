use crate::embedded::walk::resolve::for_each_bound_name;
use oxc_ast::{
    ast::{BindingPattern, ForStatementLeft, FormalParameters, IdentifierReference, Statement},
    AstKind,
};
use oxc_span::Span;

/// Only suppress module escapes. Element and local escape checks still need
/// the references inside these scopes.
#[derive(Default)]
pub(super) struct Shadows(super::FxHashMap<String, Vec<Span>>);

impl Shadows {
    pub(super) fn enter(&mut self, node: AstKind<'_>) {
        match node {
            AstKind::Function(f) => self.parameters(&f.params, f.span),
            AstKind::ArrowFunctionExpression(f) => self.parameters(&f.params, f.span),
            AstKind::BlockStatement(b) => self.locals(&b.body, b.span),
            AstKind::FunctionBody(b) => self.locals(&b.statements, b.span),
            AstKind::CatchClause(c) => {
                if let Some(param) = &c.param {
                    self.binding(&param.pattern, c.span);
                }
            }
            AstKind::ForOfStatement(f) => self.loop_left(&f.left, f.span),
            AstKind::ForInStatement(f) => self.loop_left(&f.left, f.span),
            _ => {}
        }
    }
    fn binding(&mut self, pattern: &BindingPattern<'_>, span: Span) {
        for_each_bound_name(pattern, &mut |name| {
            self.0.entry(name.to_owned()).or_default().push(span);
        });
    }
    fn loop_left(&mut self, left: &ForStatementLeft<'_>, span: Span) {
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            if !decl.kind.is_var() {
                for item in &decl.declarations {
                    self.binding(&item.id, span);
                }
            }
        }
    }
    fn parameters(&mut self, params: &FormalParameters<'_>, span: Span) {
        for param in &params.items {
            self.binding(&param.pattern, span);
        }
        if let Some(rest) = &params.rest {
            self.binding(&rest.rest.argument, span);
        }
    }
    fn locals(&mut self, body: &[Statement<'_>], span: Span) {
        for statement in body {
            if let Statement::VariableDeclaration(decl) = statement {
                for d in &decl.declarations {
                    self.binding(&d.id, span);
                }
            }
        }
    }
    pub(super) fn contains(&self, id: &IdentifierReference<'_>) -> bool {
        self.0.get(id.name.as_str()).is_some_and(|ranges| {
            ranges
                .iter()
                .rev()
                .any(|span| span.start <= id.span.start && id.span.end <= span.end)
        })
    }
}
