use super::{arguments::line_in, TypeScriptModuleFacts};
use crate::extract::ImportKind;
use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};
use oxc_semantic::Semantic;

#[derive(Debug, Clone)]
pub struct ManualMock {
    pub binding: Option<(String, String)>,
    pub wrapped: bool,
    pub paths: Vec<String>,
    pub kind: ImportKind,
    pub unknown: bool,
    pub line: u32,
}

// Keep possible manual loads separate from proof of a full replacement.
pub(super) fn collect(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
    direct: bool,
    facts: &mut TypeScriptModuleFacts,
) {
    let [arg] = call.arguments.as_slice() else {
        return;
    };
    let Some(member) = call.callee.get_inner_expression().as_member_expression() else {
        return;
    };
    if !matches!(
        member.static_property_name().and_then(|s| s.as_str()),
        Some("mock" | "doMock")
    ) {
        return;
    }
    let mut wrapped = false;
    let binding = if direct {
        None
    } else {
        let Some(binding) = imported_runner(member.object(), semantic, &mut wrapped) else {
            return;
        };
        Some(binding)
    };
    let mut kind = ImportKind::Static;
    let mut paths = Vec::new();
    let known = arg.as_expression().is_some_and(|expr| {
        let target = match expr.get_inner_expression() {
            Expression::ImportExpression(import) if import.options.is_none() => {
                kind = ImportKind::Dynamic;
                &import.source
            }
            other => other,
        };
        values(target, semantic, &mut paths, &mut 128)
    });
    facts.manual_mocks.push(ManualMock {
        binding,
        wrapped,
        paths,
        kind,
        unknown: !known,
        line: line_in(semantic.source_text(), call.span.start),
    });
}

// Use lexical identity so a shadowed runner name cannot acquire an edge.
fn imported_runner(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    wrapped: &mut bool,
) -> Option<(String, String)> {
    let symbol_of = |expr: &Expression<'_>| {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return None;
        };
        semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    };
    let mut symbol = symbol_of(expr)?;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(symbol) {
            return None;
        }
        let declaration = semantic.scoping().symbol_declaration(symbol);
        match semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(spec) => {
                let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration)
                else {
                    return None;
                };
                return (!import.import_kind.is_type() && !spec.import_kind.is_type()).then(|| {
                    (
                        crate::ast::js_literal(&import.source).into_owned(),
                        super::modules::name(&spec.imported),
                    )
                });
            }
            AstKind::VariableDeclarator(d) if d.id.get_binding_identifier().is_some() => {
                *wrapped |= !semantic.scoping().symbol_flags(symbol).is_const_variable();
                let mut expr = d.init.as_ref()?.get_inner_expression();
                if let Expression::CallExpression(call) = expr {
                    let [arg] = call.arguments.as_slice() else {
                        return None;
                    };
                    *wrapped = true;
                    expr = arg.as_expression()?;
                }
                symbol = symbol_of(expr)?;
            }
            _ => return None,
        }
    }
}

fn values(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    out: &mut Vec<String>,
    budget: &mut usize,
) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match expr.get_inner_expression() {
        Expression::StringLiteral(s) => out.push(crate::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            let Some(value) = t.quasis.first() else {
                return false;
            };
            out.push(crate::ast::template_quasi_text(value).into_owned());
        }
        Expression::ConditionalExpression(c) => {
            // Evaluate both arms even when the first is unknown. Either can add an edge.
            return values(&c.consequent, semantic, out, budget)
                & values(&c.alternate, semantic, out, budget);
        }
        Expression::Identifier(id) => {
            let Some(symbol) = id
                .reference_id
                .get()
                .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
            else {
                return false;
            };
            let AstKind::VariableDeclarator(d) = semantic
                .nodes()
                .kind(semantic.scoping().symbol_declaration(symbol))
            else {
                return false;
            };
            return semantic.scoping().symbol_flags(symbol).is_const_variable()
                && d.id.get_binding_identifier().is_some()
                && d.init
                    .as_ref()
                    .is_some_and(|value| values(value, semantic, out, budget));
        }
        _ => return false,
    }
    true
}
#[derive(Debug, Clone)]
pub struct ModuleMockCall {
    pub automock: bool,
    pub hoisted: bool,
    pub import_kind: crate::extract::ImportKind,
    pub specifier: Option<String>,
    pub factory_span: Option<super::ModuleSpan>,
    pub full: bool,
}

#[derive(Debug, Clone)]
pub struct ManualForward {
    pub local: String,
    pub input: String,
    pub wrapped: bool,
}
