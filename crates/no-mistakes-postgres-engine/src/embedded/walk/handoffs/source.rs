//! Check writes once per symbol. A busy import may occur at every call site.
use super::{AstKind, BindingPattern, Expression, Semantic, Source};
use crate::fx::FxHashSet;
use oxc_semantic::SymbolId;

pub(super) struct Sources<'a> {
    pub(super) semantic: &'a Semantic<'a>,
    unstable: FxHashSet<SymbolId>,
}

impl<'a> Sources<'a> {
    pub(super) fn new(semantic: &'a Semantic<'a>) -> Self {
        let scopes = semantic.scoping();
        let unstable = scopes
            .symbol_ids()
            .filter(|&symbol| {
                !scopes.symbol_redeclarations(symbol).is_empty()
                    || scopes.get_resolved_references(symbol).any(|r| r.is_write())
            })
            .collect();
        Self { semantic, unstable }
    }

    pub(super) fn stable(&self, id: &oxc_ast::ast::BindingIdentifier<'_>) -> Option<()> {
        (!self.unstable.contains(&id.symbol_id.get()?)).then_some(())
    }

    pub(super) fn declaration(&self, expr: &Expression<'_>) -> Option<AstKind<'a>> {
        let Expression::Identifier(id) = expr else {
            return None;
        };
        let scopes = self.semantic.scoping();
        let symbol = scopes.get_reference(id.reference_id.get()?).symbol_id()?;
        if self.unstable.contains(&symbol) {
            return None;
        }
        let nodes = self.semantic.nodes();
        let decl = scopes.symbol_declaration(symbol);
        let kind = nodes.kind(decl);
        if let AstKind::ImportSpecifier(spec) = kind {
            if spec.import_kind.is_type()
                || !matches!(nodes.parent_kind(decl), AstKind::ImportDeclaration(import) if !import.import_kind.is_type())
            {
                return None;
            }
        }
        Some(kind)
    }

    pub(super) fn source(&self, expr: &Expression<'_>) -> Option<Source> {
        let id = match self.declaration(expr)? {
            AstKind::ImportSpecifier(spec) => {
                return Some(Source::Import(spec.local.name.to_string()))
            }
            AstKind::FormalParameter(param) if param.initializer.is_none() => &param.pattern,
            AstKind::VariableDeclarator(var) => {
                let mut init = var.init.as_ref()?;
                if let Expression::AwaitExpression(awaited) = init {
                    init = &awaited.argument;
                }
                let Expression::CallExpression(call) = init else {
                    return None;
                };
                if call.optional
                    || !matches!(self.declaration(&call.callee)?, AstKind::ImportSpecifier(_))
                {
                    return None;
                }
                &var.id
            }
            _ => return None,
        };
        let BindingPattern::BindingIdentifier(id) = id else {
            return None;
        };
        Some(Source::Scoped(id.name.to_string(), id.span.start))
    }
}
