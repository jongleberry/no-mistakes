use super::syntax::Syntax;
use super::{Class as ClassFacts, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Class, ClassElement, Expression, Function,
    MethodDefinitionKind, PropertyKey, Statement,
};

pub(super) fn collect(syntax: &Syntax<'_, '_>, class: &Class<'_>) -> Option<ClassFacts> {
    if class.heritage.is_some() || !class.decorators.is_empty() {
        return None;
    }
    let mut facts = ClassFacts {
        constructor_properties: FxHashMap::default(),
        params: FxHashMap::default(),
        fields: FxHashMap::default(),
        methods: FxHashMap::default(),
    };
    for element in &class.body.body {
        if let ClassElement::PropertyDefinition(field) = element {
            if field.r#static || field.value.is_none() {
                continue;
            }
            if !field.decorators.is_empty() {
                return None;
            }
            let name = name(&field.key)?;
            facts
                .fields
                .insert(name, field_value(syntax, field.value.as_ref()?)?);
        }
        let ClassElement::MethodDefinition(method) = element else {
            continue;
        };
        if method.r#static {
            continue;
        }
        if !method.decorators.is_empty() {
            return None;
        }
        let name = name(&method.key)?;
        match method.kind {
            MethodDefinitionKind::Constructor => constructor(syntax, &method.value, &mut facts)?,
            MethodDefinitionKind::Method
                if !method.value.generator && method.value.params.items.is_empty() =>
            {
                let body = method
                    .value
                    .body
                    .as_ref()
                    .and_then(|body| syntax.statements(&body.statements).ok());
                facts.methods.insert(name, body);
            }
            _ => {
                facts.methods.insert(name, None);
            }
        }
    }
    (!facts.constructor_properties.is_empty()).then_some(facts)
}

fn constructor(syntax: &Syntax<'_, '_>, ctor: &Function<'_>, facts: &mut ClassFacts) -> Option<()> {
    if ctor
        .params
        .items
        .iter()
        .any(|param| param.initializer.is_some())
    {
        return None;
    }
    for (index, param) in ctor.params.items.iter().enumerate() {
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return None;
        };
        facts.params.insert(id.symbol_id.get()?, index);
        if param.accessibility.is_some() || param.readonly {
            facts
                .constructor_properties
                .insert(id.name.to_string(), index);
        }
    }
    for statement in &ctor.body.as_ref()?.statements {
        let Statement::ExpressionStatement(statement) = statement else {
            return None;
        };
        let Expression::AssignmentExpression(assignment) = &statement.expression else {
            return None;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return None;
        };
        if !assignment.operator.is_assign()
            || !matches!(member.object, Expression::ThisExpression(_))
        {
            return None;
        }
        let name = member.property.name.to_string();
        let value = field_value(syntax, &assignment.right)?;
        if let Value::Binding(symbol) = value {
            let index = facts.params.get(&symbol)?;
            if facts.fields.contains_key(&name)
                || facts.constructor_properties.insert(name, *index).is_some()
            {
                return None;
            }
        } else if facts.constructor_properties.contains_key(&name)
            || facts.fields.insert(name, value).is_some()
        {
            return None;
        }
    }
    Some(())
}

// Field facts are read lazily, so only retain expressions that cannot perform
// actions when the instance is created.
fn field_value(syntax: &Syntax<'_, '_>, expression: &Expression<'_>) -> Option<Value> {
    let value = syntax.value(expression).ok()?;
    is_inert_field(&value).then_some(value)
}

fn is_inert_field(value: &Value) -> bool {
    match value {
        Value::Call(callee, args, false) => {
            matches!(callee.as_ref(), Value::Member(owner, method)
                if (super::LOCATORS.contains(&method.as_str())
                    || matches!(method.as_str(), "frameLocator" | "contentFrame" | "owner" | "describe" | "and" | "or"))
                    && is_inert_field(owner))
                && args.iter().all(|arg| {
                    matches!(arg, Value::Container(options) if options.literal_options)
                        || is_inert_field(arg)
                })
        }
        Value::Member(owner, _) => is_inert_field(owner),
        Value::Binding(_)
        | Value::Import(_)
        | Value::This
        | Value::Other
        | Value::Boolean(_)
        | Value::Number(_)
        | Value::Text(_) => true,
        _ => false,
    }
}

fn name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal.value.as_str()?.to_string()),
        _ => None,
    }
}
