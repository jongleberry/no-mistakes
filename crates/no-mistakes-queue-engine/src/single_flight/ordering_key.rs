use crate::extract_helpers::static_string;
use crate::extract_job_id::referenced_symbol;
use crate::extract_model::{OrderingKey, QueueLibrary};
use crate::extract_visitor::QueueVisitor;
use crate::graph_model::InternalProducer;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ObjectPropertyKind, VariableDeclarator,
};
use oxc_syntax::symbol::SymbolId;

enum Binding {
    Key(OrderingKey),
    Alias(SymbolId),
}

#[derive(Default)]
pub(crate) struct State {
    bindings: FxHashMap<SymbolId, Binding>,
    pending: Vec<(usize, SymbolId)>,
}

fn property<'a>(expr: &'a Expression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(object) = expr.get_inner_expression() else {
        return None;
    };
    for item in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        if prop.key.static_name()? == name {
            return Some(&prop.value);
        }
    }
    None
}

fn sequential_concurrency(expr: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = expr.get_inner_expression() else {
        return false;
    };
    for item in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(prop) = item else {
            return false;
        };
        if prop.key.is_computed() {
            return false;
        }
        let Some(name) = prop.key.static_name() else {
            return false;
        };
        if name == "concurrency" {
            return matches!(prop.value.get_inner_expression(), Expression::NumericLiteral(n) if n.value == 1.0);
        }
    }
    true
}

fn ordering_key_expr<'a>(call: &'a CallExpression<'a>, index: usize) -> Option<&'a Expression<'a>> {
    if call
        .arguments
        .iter()
        .take(index)
        .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return None;
    }
    let ordering = property(call.arguments.get(index)?.as_expression()?, "ordering")?;
    if !sequential_concurrency(ordering) {
        return None;
    }
    Some(property(ordering, "key")?.get_inner_expression())
}

fn template_key(expr: &Expression<'_>, source: &str) -> Option<OrderingKey> {
    let Expression::TemplateLiteral(template) = expr else {
        return None;
    };
    if template.expressions.is_empty() {
        return None;
    }
    Some(OrderingKey::Template {
        parts: template
            .quasis
            .iter()
            .map(|quasi| no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned())
            .collect(),
        text: no_mistakes_ts_facts::ast::span_text(source, template.span)
            .trim()
            .to_string(),
    })
}

pub(crate) fn note_variable(visitor: &mut QueueVisitor<'_>, decl: &VariableDeclarator<'_>) {
    if visitor.roles.single_flight.is_empty() {
        return;
    }
    let (Some(scoping), BindingPattern::BindingIdentifier(id), Some(init)) =
        (visitor.scoping, &decl.id, &decl.init)
    else {
        return;
    };
    let Some(symbol) = id.symbol_id.get() else {
        return;
    };
    if scoping.symbol_is_mutated(symbol) || !scoping.symbol_redeclarations(symbol).is_empty() {
        return;
    }
    let init = init.get_inner_expression();
    if let Some(value) = static_string(init) {
        visitor
            .single_flight
            .bindings
            .insert(symbol, Binding::Key(OrderingKey::Static(value)));
    } else if let Some(value) = template_key(init, visitor.source) {
        visitor
            .single_flight
            .bindings
            .insert(symbol, Binding::Key(value));
    } else if let Expression::Identifier(source) = init {
        if let Some(target) = referenced_symbol(visitor, source) {
            visitor
                .single_flight
                .bindings
                .insert(symbol, Binding::Alias(target));
        }
    }
}

pub(crate) fn note_ordering_key(
    visitor: &mut QueueVisitor<'_>,
    call: &CallExpression<'_>,
    index: usize,
    producer: usize,
) {
    if visitor.roles.single_flight.is_empty() {
        return;
    }
    let Some(key) = ordering_key_expr(call, index) else {
        return;
    };
    if let Some(value) = static_string(key) {
        visitor.facts.producers[producer].ordering_key = Some(OrderingKey::Static(value));
        return;
    }
    if let Some(value) = template_key(key, visitor.source) {
        visitor.facts.producers[producer].ordering_key = Some(value);
        return;
    }
    if let Expression::Identifier(id) = key {
        if let Some(symbol) = referenced_symbol(visitor, id) {
            visitor.single_flight.pending.push((producer, symbol));
        }
    }
}

pub(crate) fn finish(visitor: &mut QueueVisitor<'_>) {
    let state = std::mem::take(&mut visitor.single_flight);
    for (producer, symbol) in state.pending {
        if let Some(value) = resolve(&state.bindings, symbol) {
            visitor.facts.producers[producer].ordering_key = Some(value);
        }
    }
}

fn resolve(bindings: &FxHashMap<SymbolId, Binding>, mut current: SymbolId) -> Option<OrderingKey> {
    let mut seen = Vec::new();
    while !seen.contains(&current) {
        seen.push(current);
        match bindings.get(&current)? {
            Binding::Key(value) => return Some(value.clone()),
            Binding::Alias(next) => current = *next,
        }
    }
    None
}

pub(super) fn producer_supports_ordering(producer: &InternalProducer) -> bool {
    producer.library != Some(QueueLibrary::BullMq)
}

#[cfg(test)]
#[path = "ordering_key_tests.rs"]
mod ordering_key_tests;
