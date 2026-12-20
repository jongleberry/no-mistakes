use super::super::destructure::binding_names;
use oxc_ast::{
    ast::{FormalParameters, IdentifierReference, Statement},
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
            _ => {}
        }
    }
    fn parameters(&mut self, params: &FormalParameters<'_>, span: Span) {
        for param in &params.items {
            for name in binding_names(&param.pattern) {
                self.0.entry(name.to_owned()).or_default().push(span);
            }
        }
    }
    fn locals(&mut self, body: &[Statement<'_>], span: Span) {
        for statement in body {
            if let Statement::VariableDeclaration(decl) = statement {
                for d in &decl.declarations {
                    for name in binding_names(&d.id) {
                        self.0.entry(name.to_owned()).or_default().push(span);
                    }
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
