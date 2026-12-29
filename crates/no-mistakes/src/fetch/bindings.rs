//! Resolve fetch URL arguments and rendered lazy wrappers by lexical binding.
//! Keep unresolved module names for the request's resolver.
use super::paths::{PathFacts, Value};
use crate::fetch::visitor::FetchVisitor;
use crate::fx::FxHashMap;
use crate::react_traits::analyze::same_file::loaded;
use no_mistakes_ts_facts::{ast::js_literal, extract::static_import_specifier};
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, JSXElementName, JSXMemberExpressionObject,
    Program,
};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};
use oxc_syntax::operator::BinaryOperator;

pub(super) fn collect(
    program: &Program<'_>,
    semantic: &Semantic<'_>,
    visitor: &FetchVisitor<'_>,
    used_imports: &mut Vec<String>,
) -> PathFacts {
    let mut paths = PathFacts::exports(program, semantic);
    let dynamic: FxHashMap<_, _> = visitor
        .fetch_spans
        .iter()
        .enumerate()
        .filter(|(index, _)| visitor.fetches[*index].dynamic)
        .map(|(index, span)| (*span, index))
        .collect();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::VariableDeclaration(decl) => {
                no_mistakes_ts_analysis::awaited_imports::for_each_binding(
                    decl,
                    |source, _, id| {
                        if id.symbol_id.get().is_some_and(|symbol| {
                            semantic
                                .scoping()
                                .get_resolved_references(symbol)
                                .any(|r| r.is_value())
                        }) {
                            used_imports.push(source.to_owned());
                        }
                    },
                );
            }
            AstKind::CallExpression(call) => {
                if let Some(index) = dynamic.get(&call.span) {
                    if let Some(value) = argument(call, semantic) {
                        paths.calls.push((*index, value));
                    }
                }
            }
            AstKind::JSXOpeningElement(opening) => {
                if let Some(value) = rendered(&opening.name, semantic) {
                    paths.rendered.push(value);
                }
            }
            _ => {}
        }
    }
    paths
}

fn rendered(name: &JSXElementName<'_>, semantic: &Semantic<'_>) -> Option<Value> {
    match name {
        JSXElementName::IdentifierReference(id) => binding(semantic, symbol(semantic, id)?),
        JSXElementName::MemberExpression(member) => {
            let JSXMemberExpressionObject::IdentifierReference(id) = &member.object else {
                return None;
            };
            let (module, None) = imported(semantic, symbol(semantic, id)?)? else {
                return None;
            };
            Some(Value::Import(module, member.property.name.to_string()))
        }
        _ => None,
    }
}

fn argument(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> Option<Value> {
    if !matches!(call.callee, Expression::Identifier(_)) {
        return None;
    }
    let expr = call
        .arguments
        .first()?
        .as_expression()?
        .get_inner_expression();
    match expr {
        Expression::Identifier(id) => binding(semantic, symbol(semantic, id)?),
        Expression::BinaryExpression(_) => literal(expr, 0).map(Value::Text),
        _ => None,
    }
}

fn symbol(semantic: &Semantic<'_>, id: &IdentifierReference<'_>) -> Option<SymbolId> {
    semantic
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()
}

fn initializer<'a>(semantic: &Semantic<'a>, symbol: SymbolId) -> Option<&'a Expression<'a>> {
    let scope = semantic.scoping();
    if !scope.symbol_flags(symbol).is_const_variable()
        || !scope.symbol_redeclarations(symbol).is_empty()
        || scope
            .get_resolved_references(symbol)
            .any(|reference| reference.is_write())
    {
        return None;
    }
    let AstKind::VariableDeclarator(var) = semantic.symbol_declaration(symbol).kind() else {
        return None;
    };
    var.id.get_binding_identifier()?;
    Some(var.init.as_ref()?.get_inner_expression())
}

pub(super) fn binding(semantic: &Semantic<'_>, symbol: SymbolId) -> Option<Value> {
    if let Some(init) = initializer(semantic, symbol) {
        return initializer_value(init, semantic);
    }
    let (module, name) = imported(semantic, symbol)?;
    Some(Value::Import(module, name?))
}

pub(super) fn literal(expr: &Expression<'_>, depth: usize) -> Option<String> {
    let expr = expr.get_inner_expression();
    if let Expression::BinaryExpression(binary) = expr {
        if binary.operator != BinaryOperator::Addition || depth >= 32 {
            return None;
        }
        let mut text = literal(&binary.left, depth + 1)?;
        text.push_str(&literal(&binary.right, depth + 1)?);
        return Some(text);
    }
    static_import_specifier(expr)
}

fn imported(semantic: &Semantic<'_>, symbol: SymbolId) -> Option<(String, Option<String>)> {
    let node = semantic.symbol_declaration(symbol);
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(node.id()) else {
        return None;
    };
    if import.import_kind.is_type() {
        return None;
    }
    let name = match node.kind() {
        AstKind::ImportSpecifier(spec) if !spec.import_kind.is_type() => {
            Some(spec.imported.name().to_string())
        }
        AstKind::ImportDefaultSpecifier(_) => Some("default".to_string()),
        AstKind::ImportNamespaceSpecifier(_) => None,
        _ => return None,
    };
    Some((js_literal(&import.source).into_owned(), name))
}

pub(super) fn initializer_value(expr: &Expression<'_>, semantic: &Semantic<'_>) -> Option<Value> {
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return literal(expr, 0).map(Value::Text);
    };
    let (callee, member) = match call.callee.get_inner_expression() {
        Expression::Identifier(id) => (id.as_ref(), false),
        Expression::StaticMemberExpression(access) if access.property.name == "lazy" => {
            (access.object.get_identifier_reference()?, true)
        }
        _ => return None,
    };
    let (module, name) = imported(semantic, symbol(semantic, callee)?)?;
    if module != "react"
        || !matches!(
            (member, name.as_deref()),
            (true, None | Some("default")) | (false, Some("lazy"))
        )
    {
        return None;
    }
    let (specifier, _) = loaded(call.arguments.first()?.as_expression()?)?;
    Some(Value::Lazy(specifier))
}

pub(super) fn may_export_value(program: &Program<'_>) -> bool {
    use oxc_ast::ast::{Declaration, Statement};
    program.body.iter().any(|statement| match statement {
        Statement::ExportDeclaration(export) => {
            matches!(export.declaration, Declaration::VariableDeclaration(_))
        }
        Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression().is_some(),
        Statement::ExportNamedDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::ExportAllDeclaration(_) => true,
        _ => false,
    })
}
