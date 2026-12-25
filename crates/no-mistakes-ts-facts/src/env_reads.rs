use oxc_ast::{
    ast::{Expression, StaticMemberExpression},
    AstKind,
};
use oxc_semantic::{NodeId, Semantic, SemanticBuilder};
use oxc_span::GetSpan;
use oxc_syntax::operator::AssignmentOperator;
use std::collections::BTreeSet;
use std::path::Path;
mod bindings;
use bindings::{process_binding, ProcessBinding};
mod specifiers;

#[derive(Debug, Default)]
pub struct EnvReads {
    pub names: BTreeSet<String>,
    pub unknown: bool,
    pub unparseable: bool,
    pub specifiers: BTreeSet<String>,
    pub unbounded_import: bool,
}

pub fn collect(path: &Path, source: &str) -> EnvReads {
    crate::ast::with_program(path, source, |program, _| from_program(program)).unwrap_or_else(
        |_| EnvReads {
            unparseable: true,
            ..EnvReads::default()
        },
    )
}

fn from_program(program: &oxc_ast::ast::Program<'_>) -> EnvReads {
    let built = SemanticBuilder::new()
        .with_build_nodes(true)
        .with_check_syntax_error(true)
        .build(program);
    if !built.diagnostics.is_empty() {
        return EnvReads {
            unparseable: true,
            ..EnvReads::default()
        };
    }
    let semantic = &built.semantic;
    let mut out = EnvReads::default();
    for node in semantic.nodes().iter() {
        specifiers::scan_kind(&node.kind(), &mut out);
        match node.kind() {
            AstKind::StaticMemberExpression(member) => {
                scan_static(semantic, node.id(), member, &mut out);
            }
            AstKind::IdentifierReference(ident) => {
                scan_identifier(semantic, node.id(), ident, &mut out);
            }
            AstKind::ComputedMemberExpression(member)
                if is_process_env(semantic, &member.object) =>
            {
                match member.expression.get_inner_expression() {
                    Expression::StringLiteral(name) => {
                        if let Some(value) = name.value.as_str() {
                            if !is_write_target(semantic, node.id(), member.span) {
                                out.names.insert(value.to_string());
                            }
                        } else {
                            out.unknown = true;
                        }
                    }
                    _ => out.unknown = true,
                }
            }
            _ => {}
        }
    }
    out
}

fn scan_identifier(
    semantic: &Semantic<'_>,
    node: NodeId,
    ident: &oxc_ast::ast::IdentifierReference<'_>,
    out: &mut EnvReads,
) {
    let Some(part) = process_binding(semantic, ident) else {
        return;
    };
    if member_is_object(semantic, node, ident.span) {
        return;
    }
    if matches!(part, ProcessBinding::Env | ProcessBinding::Process) {
        out.unknown = true;
    }
}

fn scan_static(
    semantic: &Semantic<'_>,
    node: NodeId,
    member: &StaticMemberExpression<'_>,
    out: &mut EnvReads,
) {
    if is_process_env(semantic, &member.object) {
        if !is_write_target(semantic, node, member.span) {
            out.names.insert(member.property.name.to_string());
        }
        return;
    }
    if member.property.name != "env" || !unshadowed_process(semantic, &member.object) {
        return;
    }
    if is_write_target(semantic, node, member.span) || member_is_object(semantic, node, member.span)
    {
        return;
    }
    out.unknown = true;
}

fn member_is_object(semantic: &Semantic<'_>, node: NodeId, span: oxc_span::Span) -> bool {
    match semantic.nodes().parent_kind(node) {
        AstKind::StaticMemberExpression(parent) => parent.object.span() == span,
        AstKind::ComputedMemberExpression(parent) => parent.object.span() == span,
        _ => false,
    }
}

fn is_write_target(semantic: &Semantic<'_>, node: NodeId, span: oxc_span::Span) -> bool {
    match semantic.nodes().parent_kind(node) {
        AstKind::AssignmentExpression(parent) => {
            parent.left.span() == span && parent.operator == AssignmentOperator::Assign
        }
        AstKind::UnaryExpression(parent) => {
            parent.operator == oxc_syntax::operator::UnaryOperator::Delete
                && parent.argument.span() == span
        }
        _ => false,
    }
}

fn is_process_env(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            member.property.name == "env" && unshadowed_process(semantic, &member.object)
        }
        Expression::ComputedMemberExpression(member) => {
            matches!(
                member.expression.get_inner_expression(),
                Expression::StringLiteral(name) if name.value.as_str() == Some("env")
            ) && unshadowed_process(semantic, &member.object)
        }
        Expression::Identifier(ident) => {
            process_binding(semantic, ident) == Some(ProcessBinding::Env)
        }
        _ => false,
    }
}

fn unshadowed_process(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::Identifier(ident) => {
            process_binding(semantic, ident) == Some(ProcessBinding::Process)
        }
        Expression::StaticMemberExpression(member) => {
            member.property.name == "process" && unshadowed_global_object(semantic, &member.object)
        }
        Expression::CallExpression(_) => bindings::requires_process(expression),
        _ => false,
    }
}

fn unshadowed_global_object(semantic: &Semantic<'_>, expression: &Expression<'_>) -> bool {
    let Expression::Identifier(ident) = expression.get_inner_expression() else {
        return false;
    };
    if ident.name != "globalThis" && ident.name != "global" {
        return false;
    }
    ident
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
        .is_none()
}

#[cfg(test)]
mod tests;
