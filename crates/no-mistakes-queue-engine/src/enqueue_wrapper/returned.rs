use super::selection::{const_value, local_value, Selected};
use super::{referenced_symbol, Name, ProducerBinding, QueueVisitor};
use crate::extract_helpers::static_string;
use crate::extract_job_id::is_imported_callee;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, ObjectPropertyKind};
use std::collections::HashMap;

mod body;
pub(crate) use body::index;
mod link;
pub(super) use link::target;

#[derive(Clone, Debug, Default)]
pub(crate) struct Returned {
    pub(crate) resolved: std::collections::HashSet<(usize, ProducerBinding, String)>,
    definitions: HashMap<u32, Factory>,
    exports: HashMap<String, u32>,
    pub(crate) bodies: std::collections::HashSet<u32>,
    pub(super) calls: HashMap<usize, Invocation>,
}

#[derive(Clone, Debug)]
struct Factory {
    queue: Field,
    job: Field,
    options: bool,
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
pub(super) struct Invocation {
    factory: Reference,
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
            if is_imported_callee(visitor, expr)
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
) -> Option<()> {
    let Expression::Identifier(id) = factory.callee.get_inner_expression() else {
        return None;
    };
    let symbol = referenced_symbol(visitor, id)?;
    let scope = visitor.scoping?;
    let reference = if is_imported_callee(visitor, &factory.callee) {
        Reference::Imported(id.name.to_string())
    } else {
        let at = scope.symbol_span(symbol).start;
        visitor.facts.returned.definitions.get(&at)?;
        Reference::Local(at)
    };
    let mut invocation = Invocation {
        factory: reference,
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
    let index = visitor.facts.enqueue_wrappers.len();
    visitor.facts.returned.calls.insert(index, invocation);
    Some(())
}

pub(crate) fn candidate(source: &str) -> bool {
    source.contains("const")
        && source.contains("import")
        && source.contains('{')
        && source.matches('(').nth(1).is_some()
}

fn field<'a>(
    v: &QueueVisitor<'a>,
    param: &'a BindingPattern<'a>,
    expr: &'a Expression<'a>,
) -> Option<Field> {
    let scope = v.scoping?;
    match (param, expr.get_inner_expression()) {
        (BindingPattern::ObjectPattern(pattern), Expression::Identifier(id)) => {
            let symbol = referenced_symbol(v, id)?;
            for prop in &pattern.properties {
                let Some(binding) = prop.value.get_binding_identifier() else {
                    continue;
                };
                if binding.symbol_id.get() != Some(symbol)
                    || prop.key.is_computed()
                    || !body::stable(scope, binding)
                {
                    continue;
                }
                let fallback = match &prop.value {
                    BindingPattern::AssignmentPattern(a) => Some(value(v, &a.right)),
                    _ => None,
                };
                return Some(Field {
                    key: property_key_name(&prop.key)?.to_string(),
                    fallback,
                });
            }
            None
        }
        (
            BindingPattern::BindingIdentifier(binding),
            Expression::StaticMemberExpression(member),
        ) => {
            let Expression::Identifier(id) = member.object.get_inner_expression() else {
                return None;
            };
            (binding.symbol_id.get() == Some(referenced_symbol(v, id)?)
                && body::stable(scope, binding))
            .then(|| Field {
                key: member.property.name.to_string(),
                fallback: None,
            })
        }
        _ => None,
    }
}
