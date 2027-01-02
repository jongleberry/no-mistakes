use super::FileFacts;
use crate::test_flow::StaticValue;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement, UnaryOperator,
    VariableDeclaration,
};
use oxc_ast::AstKind;
use oxc_semantic::{AstNodes, NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;
use std::sync::Arc;

pub(super) fn initial_facts<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
) -> FileFacts {
    let mut const_strings = FxHashMap::default();
    let mut static_values = FxHashMap::default();
    collect_consts(program, semantic, &mut const_strings, &mut static_values);
    FileFacts {
        const_strings,
        static_values,
        ..FileFacts::default()
    }
}

fn collect_consts<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
    strings: &mut FxHashMap<SymbolId, Arc<str>>,
    values: &mut FxHashMap<SymbolId, StaticValue>,
) {
    for statement in &program.body {
        let (decl, exported) = match statement {
            Statement::VariableDeclaration(decl) => (decl.as_ref(), false),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => (decl.as_ref(), true),
                _ => continue,
            },
            _ => continue,
        };
        record_const_declaration(decl, exported, semantic, strings, values);
    }
}

fn record_const_declaration<'ast>(
    decl: &'ast VariableDeclaration<'ast>,
    exported: bool,
    semantic: &Semantic<'ast>,
    strings: &mut FxHashMap<SymbolId, Arc<str>>,
    values: &mut FxHashMap<SymbolId, StaticValue>,
) {
    if !(decl.kind.is_const() || decl.kind == oxc_ast::ast::VariableDeclarationKind::Let) {
        return;
    }
    let scope = semantic.scoping();
    for item in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &item.id else {
            continue;
        };
        let Some(symbol) = id.symbol_id.get() else {
            continue;
        };
        if scope.symbol_is_mutated(symbol) {
            continue;
        }
        let Some(init) = &item.init else {
            continue;
        };
        let expr = init.get_inner_expression();
        if let Some(text) = static_string(expr) {
            strings.insert(symbol, text.clone());
            values.insert(symbol, StaticValue::Text(text));
        } else if let Some(val) = static_primitive(expr) {
            values.insert(symbol, val);
        } else if !exported && only_member_reads(semantic, symbol) {
            if let Some(val) = static_flat_map(expr) {
                values.insert(symbol, val);
            }
        }
    }
}

fn only_member_reads(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    let nodes = semantic.nodes();
    semantic.symbol_references(symbol).all(|reference| {
        if !reference.is_read() || reference.is_write() {
            return false;
        }
        let mut node = reference.node_id();
        let mut members = 0usize;
        loop {
            let span = nodes.kind(node).span();
            let step = match nodes.parent_kind(node) {
                AstKind::StaticMemberExpression(m) if m.object.span() == span => true,
                AstKind::ComputedMemberExpression(m) if m.object.span() == span => true,
                AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ChainExpression(_) => false,
                _ => break,
            };
            members += usize::from(step);
            node = nodes.parent_id(node);
        }
        members > 0 && !is_mutated_or_called_member(nodes, node, members)
    })
}

fn is_mutated_or_called_member(nodes: &AstNodes<'_>, node: NodeId, members: usize) -> bool {
    let span = nodes.kind(node).span();
    match nodes.parent_kind(node) {
        AstKind::AssignmentExpression(a) => a.left.span() == span,
        AstKind::ForOfStatement(s) => s.left.span() == span,
        AstKind::ForInStatement(s) => s.left.span() == span,
        AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::ObjectAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_) => true,
        AstKind::AssignmentTargetWithDefault(d) => d.binding.span() == span,
        AstKind::AssignmentTargetPropertyProperty(p) => p.binding.span() == span,
        AstKind::CallExpression(c) => members == 1 && c.callee.span() == span,
        AstKind::NewExpression(c) => members == 1 && c.callee.span() == span,
        AstKind::TaggedTemplateExpression(t) => members == 1 && t.tag.span() == span,
        _ => false,
    }
}

fn static_string(expression: &Expression<'_>) -> Option<Arc<str>> {
    match expression {
        Expression::StringLiteral(lit) => lit.value.as_str().map(Arc::from),
        Expression::TemplateLiteral(tpl) if tpl.expressions.is_empty() => tpl
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked.as_ref())
            .and_then(|cooked| cooked.as_str())
            .map(Arc::from),
        _ => None,
    }
}

fn static_primitive(expression: &Expression<'_>) -> Option<StaticValue> {
    if let Some(text) = static_string(expression) {
        return Some(StaticValue::Text(text));
    }
    match expression {
        Expression::BooleanLiteral(lit) => Some(StaticValue::Boolean(lit.value)),
        Expression::NumericLiteral(lit) => Some(StaticValue::Number(lit.value)),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            let Expression::NumericLiteral(lit) = unary.argument.get_inner_expression() else {
                return None;
            };
            Some(StaticValue::Number(-lit.value))
        }
        _ => None,
    }
}

fn static_flat_map(expression: &Expression<'_>) -> Option<StaticValue> {
    let Expression::ObjectExpression(object) = expression.get_inner_expression() else {
        return None;
    };
    let mut fields = FxHashMap::default();
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        if prop.key.is_computed() || prop.key.is_specific_static_name("__proto__") {
            return None;
        }
        let key: Arc<str> = prop.key.static_name()?.as_str()?.into();
        let parsed = static_primitive(prop.value.get_inner_expression())?;
        fields.insert(key, parsed);
    }
    Some(StaticValue::Object(fields))
}
