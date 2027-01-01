use super::selection::{const_value, local_value, Selected};
use super::{referenced_symbol, Name, ProducerBinding, QueueVisitor};
use crate::extract_helpers::static_string;
pub(crate) mod demand;
pub(crate) use demand::candidate;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};
use std::collections::HashMap;

mod body;
mod context;
mod coverage;
mod field;
pub(crate) use coverage::{finish as settle_bodies, hold};
pub(crate) mod senders;
pub(crate) use body::index;
pub(crate) use senders::finish;
mod link;
pub(super) use link::target;

#[derive(Clone, Debug, Default)]
pub(crate) struct Returned {
    pub(crate) resolved:
        HashMap<(usize, ProducerBinding, String), Option<crate::facts::QueueLibrary>>,
    definitions: HashMap<u32, Factory>,
    exports: HashMap<String, u32>,
    bodies: HashMap<u32, u32>,
    pub(crate) type_only: std::collections::HashSet<String>,
    pub(super) enabled: bool,
    pub(crate) senders: senders::Senders,
    pub(crate) calls: Vec<Invocation>,
}

#[derive(Clone, Debug)]
struct Factory {
    queue: Field,
    job: Field,
    tokens: Vec<crate::facts::wrapper::Token>,
    options: crate::facts::JobOptionEvidence,
    checks: Vec<crate::facts::LocalCheck>,
    coverage: coverage::Coverage,
}

#[derive(Clone, Debug)]
struct Field {
    key: String,
    fallback: Option<Value>,
}

#[derive(Clone, Debug, Default)]
struct Value {
    queue: Option<ProducerBinding>,
    job: Option<Name>,
}

#[derive(Clone, Debug)]
pub(crate) struct Invocation {
    factory: Reference,
    pub(super) export: Option<String>,
    line: usize,
    pub(crate) worker_index: Option<usize>,
    context: Option<Box<context::Context>>,
    properties: HashMap<String, Value>,
    closed: bool,
}

#[derive(Clone, Debug)]
enum Reference {
    Local(u32),
    Imported(String),
}

fn value<'a>(visitor: &QueueVisitor<'a>, expr: &'a Expression<'a>) -> Value {
    let expr = expr.get_inner_expression();
    // Defaults are indexed before the normal import walk. The symbol already
    // distinguishes a value import from a shadowing parameter or type import.
    let imported = match expr {
        Expression::Identifier(id)
            if demand::imported(visitor, expr)
                && visitor.wrapper_mutations.stable_import(id.name.as_str()) =>
        {
            Some(id.name.to_string())
        }
        _ => None,
    };
    let job = local_value(visitor, expr)
        .and_then(static_string)
        .map(Name::Literal)
        .or_else(|| {
            imported.clone().map(|local| Name::Import {
                local,
                property: None,
            })
        });
    let queue = match expr {
        Expression::Identifier(id)
            if imported.is_some() || const_value(visitor, expr).is_some() =>
        {
            let binding = visitor.producer_binding(id.name.as_str(), id.span.start);
            (!visitor.receiver_replaced(&binding)).then_some(binding)
        }
        _ => None,
    };
    Value { queue, job }
}

pub(super) fn capture<'a>(
    visitor: &mut QueueVisitor<'a>,
    factory: &'a CallExpression<'a>,
    call: Option<&CallExpression<'_>>,
    export: Option<&str>,
) -> Option<()> {
    let Expression::Identifier(id) = factory.callee.get_inner_expression() else {
        return None;
    };

    let reference = if demand::imported(visitor, &factory.callee) {
        if !matches!(
            Selected::argument(factory, 0).value(),
            Some(Expression::ObjectExpression(_) | Expression::Identifier(_))
        ) {
            return None;
        }
        Reference::Imported(id.name.to_string())
    } else {
        let at = visitor
            .scoping?
            .symbol_span(referenced_symbol(visitor, id)?)
            .start;
        visitor.facts.returned.definitions.get(&at)?;
        if let Some(call) = call {
            coverage::account(visitor, at, factory, call);
        }
        Reference::Local(at)
    };
    let mut invocation = Invocation {
        factory: reference,
        export: export.map(str::to_owned),
        line: crate::source::line_number(visitor.source, call.unwrap_or(factory).span.start),
        worker_index: None,
        context: call.and_then(|call| context::Context::read(visitor, call)),
        properties: HashMap::new(),
        closed: false,
    };
    if let Some(Expression::ObjectExpression(object)) = Selected::argument(factory, 0)
        .value()
        .and_then(|expr| local_value(visitor, expr))
    {
        invocation.closed = true;
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(prop) = property {
                if !prop.key.is_computed() {
                    if let Some(key) = property_key_name(&prop.key).filter(|key| key != "__proto__")
                    {
                        invocation
                            .properties
                            .insert(key.to_string(), value(visitor, &prop.value));
                        continue;
                    }
                }
            }
            // A spread or computed key can replace everything to its left.
            invocation.properties.clear();
            invocation.closed = false;
        }
    }
    visitor
        .workers
        .own_sender(visitor.facts.returned.calls.len());
    visitor.facts.returned.calls.push(invocation);
    Some(())
}

impl Returned {
    pub(crate) fn body_checks(&mut self, start: u32) -> &mut Vec<crate::facts::LocalCheck> {
        &mut self
            .definitions
            .get_mut(&self.bodies[&start])
            .expect("indexed factory")
            .checks
    }

    pub(crate) fn body_options(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::facts::JobOptionEvidence> {
        self.definitions
            .values_mut()
            .map(|factory| &mut factory.options)
    }

    pub(crate) fn is_body(&self, at: u32) -> bool {
        self.bodies.contains_key(&at)
    }

    pub(crate) fn has_definitions(&self) -> bool {
        !self.definitions.is_empty()
    }
}
