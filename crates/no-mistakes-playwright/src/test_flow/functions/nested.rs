use super::{lower_function, FileFacts, Syntax};
use oxc_ast::ast::{Function, FunctionType, IdentifierReference};
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;
use oxc_span::Span;

/// A suite declaration gets a fresh call frame. Refuse closures over
/// suite-local state because that frame cannot reconstruct the captures.
pub(in crate::test_flow) fn collect<'ast>(
    syntax: &Syntax<'_, 'ast>,
    function: &Function<'ast>,
    facts: &mut FileFacts,
) {
    let Some(id) = function.id.as_ref().and_then(|id| id.symbol_id.get()) else {
        return;
    };
    let scope = syntax.semantic.scoping();
    if function.r#type != FunctionType::FunctionDeclaration
        || scope.symbol_scope_id(id) == scope.root_scope_id()
        || scope.symbol_is_mutated(id)
    {
        return;
    }
    let mut captures = Captures {
        scope,
        span: function.span,
        found: false,
    };
    captures.visit_function(function, oxc_semantic::ScopeFlags::empty());
    if captures.found {
        return;
    }
    if let Some(body) = lower_function(syntax, function) {
        facts.nested.insert(id, body);
    }
}

struct Captures<'a> {
    scope: &'a Scoping,
    span: Span,
    found: bool,
}

impl<'ast> Visit<'ast> for Captures<'_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| self.scope.get_reference(r).symbol_id())
        else {
            return;
        };
        self.found |= self.scope.symbol_scope_id(symbol) != self.scope.root_scope_id()
            && !self.span.contains_inclusive(self.scope.symbol_span(symbol));
    }
}
