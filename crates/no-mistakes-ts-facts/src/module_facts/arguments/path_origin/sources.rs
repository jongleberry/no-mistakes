//! Path origins that start outside the expression: env vars, parameters, getters.
use super::{PathOrigin, Projector};
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::borrow::Cow;

/// True for the unshadowed global `process`.
pub(in super::super) fn process_global(
    semantic: &Semantic<'_>,
    expression: &Expression<'_>,
) -> bool {
    let Expression::Identifier(process) = expression.get_inner_expression() else {
        return false;
    };
    process.name == "process"
        && process.reference_id.get().is_some_and(|reference| {
            semantic
                .scoping()
                .get_reference(reference)
                .symbol_id()
                .is_none()
        })
}

/// True for the unshadowed global `process.env`.
pub(in super::super) fn is_process_env(
    semantic: &Semantic<'_>,
    expression: &Expression<'_>,
) -> bool {
    let Expression::StaticMemberExpression(member) = expression.get_inner_expression() else {
        return false;
    };
    member.property.name == "env" && process_global(semantic, &member.object)
}

/// The variable named by `process.env.NAME` or `process.env["NAME"]`.
pub(in super::super) fn env_name(
    semantic: &Semantic<'_>,
    expression: &Expression<'_>,
) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            is_process_env(semantic, &member.object).then(|| member.property.name.to_string())
        }
        Expression::ComputedMemberExpression(member) => {
            let Expression::StringLiteral(key) = member.expression.get_inner_expression() else {
                return None;
            };
            is_process_env(semantic, &member.object)
                .then(|| crate::ast::js_literal(key).into_owned())
        }
        _ => None,
    }
}

impl<'a> Projector<'a, '_> {
    pub(super) fn node_process(&mut self, expression: &Expression<'a>) -> bool {
        if process_global(self.semantic, expression) {
            return true;
        }
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        let Some(symbol) = self.binding_symbol(id) else {
            return false;
        };
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        if let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) {
            return !import.import_kind.is_type()
                && matches!(
                    crate::ast::js_literal(&import.source).as_ref(),
                    "node:process" | "process"
                )
                && match nodes.kind(declaration) {
                    AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
                        true
                    }
                    AstKind::ImportSpecifier(binding) => {
                        !binding.import_kind.is_type()
                            && crate::module_facts::modules::name(&binding.imported) == "default"
                    }
                    _ => false,
                };
        }
        self.const_init(id)
            .and_then(|init| self.global_require_source(init))
            .is_some_and(|source| matches!(source.as_ref(), "node:process" | "process"))
    }

    pub(super) fn global_require_source(
        &self,
        expression: &Expression<'a>,
    ) -> Option<Cow<'a, str>> {
        let Expression::CallExpression(call) = expression.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(loader) = call.callee.get_inner_expression() else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        let Expression::StringLiteral(source) = argument.as_expression()?.get_inner_expression()
        else {
            return None;
        };
        (loader.name == "require"
            && loader.reference_id.get().is_some_and(|reference| {
                self.semantic
                    .scoping()
                    .get_reference(reference)
                    .symbol_id()
                    .is_none()
            }))
        .then(|| crate::ast::js_literal(source))
    }

    pub(super) fn env_origin(&mut self, expression: &Expression<'a>) -> PathOrigin {
        match env_name(self.semantic, expression) {
            Some(name) => PathOrigin {
                env_diagnostic: Some(Box::new(super::super::EnvDiagnostic {
                    name: name.clone(),
                    fallback: None,
                    captured: false,
                    line: super::super::line_in(
                        self.semantic.source_text(),
                        expression.span().start,
                    ),
                })),
                env: Some(name),
                value_kind: super::super::PathValueKind::Scalar,
                ..PathOrigin::unknown()
            },
            None => PathOrigin::unknown(),
        }
    }

    /// 1-based line of a write to a simple parameter, when the binding is one.
    pub(super) fn reassigned_parameter(&mut self, id: &IdentifierReference<'a>) -> Option<u32> {
        let semantic = self.semantic;
        let symbol = self.binding_symbol(id)?;
        let mut declaration = semantic.scoping().symbol_declaration(symbol);
        let mut parameter = None;
        for _ in 0..3 {
            if let AstKind::FormalParameter(found) = semantic.nodes().kind(declaration) {
                parameter = Some(found);
                break;
            }
            declaration = semantic.nodes().parent_id(declaration);
        }
        let parameter = parameter?;
        if !matches!(parameter.pattern, BindingPattern::BindingIdentifier(_)) {
            return None;
        }
        semantic
            .scoping()
            .get_resolved_references(symbol)
            .find(|reference| reference.flags().is_write())
            .map(|reference| {
                super::super::line_in(
                    semantic.source_text(),
                    semantic.nodes().kind(reference.node_id()).span().start,
                )
            })
    }
}
