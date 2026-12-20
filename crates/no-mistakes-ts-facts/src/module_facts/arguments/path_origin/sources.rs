//! Path origins that start outside the expression: env vars, parameters, getters.
use super::{PathOrigin, Projector};
use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression, IdentifierReference},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;

/// True for the unshadowed global `process`.
pub(in super::super) fn process_global(
    semantic: &Semantic<'_>,
    expression: &Expression<'_>,
) -> bool {
    unshadowed_global(semantic, expression, "process")
}

fn unshadowed_global(semantic: &Semantic<'_>, expression: &Expression<'_>, name: &str) -> bool {
    let Expression::Identifier(ident) = expression.get_inner_expression() else {
        return false;
    };
    ident.name == name
        && ident.reference_id.get().is_some_and(|reference| {
            semantic
                .scoping()
                .get_reference(reference)
                .symbol_id()
                .is_none()
        })
}

fn bun_import_kind<'a>(
    semantic: &Semantic<'a>,
    expression: &Expression<'_>,
) -> Option<AstKind<'a>> {
    let Expression::Identifier(ident) = expression.get_inner_expression() else {
        return None;
    };
    let symbol = ident
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())?;
    let nodes = semantic.nodes();
    let declaration = semantic.scoping().symbol_declaration(symbol);
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return None;
    };
    (!import.import_kind.is_type() && crate::ast::js_literal(&import.source) == "bun")
        .then(|| nodes.kind(declaration))
}

fn bun_module_object(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    match bun_import_kind(semantic, expression) {
        Some(AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_)) => true,
        Some(AstKind::ImportSpecifier(binding)) => {
            !binding.import_kind.is_type()
                && crate::module_facts::modules::name(&binding.imported) == "default"
        }
        _ => false,
    }
}

fn bun_env_import(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    matches!(
        bun_import_kind(semantic, expression),
        Some(AstKind::ImportSpecifier(binding))
            if !binding.import_kind.is_type()
                && crate::module_facts::modules::name(&binding.imported) == "env"
    )
}

/// True for an object whose `.env` property is the process environment (`process`, `Bun`, or `bun` module).
pub(in super::super) fn is_env_owner(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    process_global(semantic, expression)
        || unshadowed_global(semantic, expression, "Bun")
        || bun_module_object(semantic, expression)
}

/// True for the unshadowed global `process.env`, `Bun.env`, or `env` imported from `"bun"`.
pub(in super::super) fn is_process_env(
    semantic: &Semantic<'_>,
    expression: &Expression<'_>,
) -> bool {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            member.property.name == "env" && is_env_owner(semantic, &member.object)
        }
        _ => bun_env_import(semantic, expression),
    }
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
    pub(super) fn global_require_source(&self, expression: &Expression<'a>) -> Option<String> {
        let Expression::CallExpression(call) = expression.get_inner_expression() else {
            return None;
        };
        self.global_require_call_source(call)
    }

    pub(super) fn global_require_call_source(&self, call: &CallExpression<'a>) -> Option<String> {
        let Expression::Identifier(loader) = call.callee.get_inner_expression() else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        let reference = loader.reference_id.get()?;
        if loader.name != "require"
            || self
                .semantic
                .scoping()
                .get_reference(reference)
                .symbol_id()
                .is_some()
        {
            return None;
        }
        crate::extract::static_import_specifier(argument.as_expression()?.get_inner_expression())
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
