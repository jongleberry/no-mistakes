use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, PropertyKey, TemplateLiteral};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) type ConstMap = FxHashMap<String, StaticValue>;

#[derive(Default)]
pub(super) struct ConstScopes {
    scopes: Vec<ConstMap>,
    bound_undefined_spans: Option<FxHashSet<u32>>,
}

impl ConstScopes {
    pub(super) fn empty() -> Self {
        Self::default()
    }

    pub(super) fn with_root(bound_undefined_spans: FxHashSet<u32>) -> Self {
        Self {
            scopes: vec![ConstMap::default()],
            bound_undefined_spans: Some(bound_undefined_spans),
        }
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.scopes.is_empty()
    }

    fn is_global_undefined(&self, span_start: u32) -> bool {
        self.bound_undefined_spans
            .as_ref()
            .is_some_and(|bound| !bound.contains(&span_start))
    }
}

#[derive(Clone, Debug)]
pub(super) enum StaticValue {
    String(String),
    Number(f64),
    Bool(bool),
    NullOrUndefined,
    Array,
    Object(super::fetch_options::FetchObjectSummary),
    /// A declared name with no tracked static value. It hides outer constants.
    Unknown,
}

pub(super) fn push_scope(scopes: &mut ConstScopes) {
    scopes.scopes.push(ConstMap::default());
}

pub(super) fn pop_scope(scopes: &mut ConstScopes) {
    if scopes.scopes.len() > 1 {
        scopes.scopes.pop();
    }
}

pub(super) fn record_const(
    scopes: &mut ConstScopes,
    name: &str,
    init: &Expression<'_>,
    is_mutated: bool,
) {
    let Some(value) = static_value(init, scopes) else {
        record_unknown(scopes, name);
        return;
    };
    if is_mutated_container(&value, is_mutated) {
        record_unknown(scopes, name);
        return;
    }
    insert_new(scopes, name, value);
}

pub(super) fn record_unknown(scopes: &mut ConstScopes, name: &str) {
    insert_new(scopes, name, StaticValue::Unknown);
}

pub(super) fn try_record_resolved(
    scopes: &mut ConstScopes,
    name: &str,
    init: &Expression<'_>,
    is_mutated: bool,
) -> bool {
    let Some(value) = static_value(init, scopes) else {
        return false;
    };
    if is_mutated_container(&value, is_mutated) {
        return false;
    }
    if let Some(scope) = scopes.scopes.last_mut() {
        scope.insert(name.to_string(), value);
    }
    true
}

fn is_mutated_container(value: &StaticValue, is_mutated: bool) -> bool {
    is_mutated && matches!(value, StaticValue::Object(_) | StaticValue::Array)
}

fn insert_new(scopes: &mut ConstScopes, name: &str, value: StaticValue) {
    let Some(scope) = scopes.scopes.last_mut() else {
        return;
    };
    scope.entry(name.to_string()).or_insert(value);
}

pub(super) fn static_value(expr: &Expression<'_>, scopes: &ConstScopes) -> Option<StaticValue> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(literal) => Some(StaticValue::String(
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
        )),
        Expression::BooleanLiteral(literal) => Some(StaticValue::Bool(literal.value)),
        Expression::NumericLiteral(literal) => Some(StaticValue::Number(literal.value)),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Some(StaticValue::String(template_text(template)))
        }
        Expression::NullLiteral(_) => Some(StaticValue::NullOrUndefined),
        Expression::ArrayExpression(_) => Some(StaticValue::Array),
        Expression::ObjectExpression(object) => Some(StaticValue::Object(
            super::fetch_options::summarize_object(object, scopes),
        )),
        Expression::Identifier(identifier) => match lookup(scopes, identifier.name.as_str()) {
            Some(StaticValue::Unknown) => None,
            Some(value) => Some(value.clone()),
            None if identifier.name.as_str() == "undefined"
                && scopes.is_global_undefined(identifier.span.start) =>
            {
                Some(StaticValue::NullOrUndefined)
            }
            None => None,
        },
        _ => None,
    }
}

pub(super) fn lookup<'a>(scopes: &'a ConstScopes, name: &str) -> Option<&'a StaticValue> {
    scopes.scopes.iter().rev().find_map(|scope| scope.get(name))
}

pub(super) fn resolved_bool(expr: &Expression<'_>, scopes: &ConstScopes) -> Option<bool> {
    match static_value(expr, scopes)? {
        StaticValue::Bool(value) => Some(value),
        _ => None,
    }
}

pub(super) fn property_name(key: &PropertyKey<'_>) -> Option<String> {
    no_mistakes_ts_facts::ast::property_key_name(key).map(std::borrow::Cow::into_owned)
}

fn template_text(template: &TemplateLiteral<'_>) -> String {
    template
        .quasis
        .iter()
        .map(|quasi| no_mistakes_ts_facts::ast::template_quasi_text(quasi))
        .collect()
}
