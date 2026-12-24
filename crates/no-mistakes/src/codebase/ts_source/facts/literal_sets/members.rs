use super::{LiteralSet, Target};
use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectPropertyKind, TSLiteral, TSType, TemplateLiteral,
};
use oxc_span::{GetSpan, Span};

/// What one place in a declaration adds to a set of strings.
enum Member {
    Text(String),
    /// Certain to be no string, so the set stays complete without it.
    NotText,
    Unknown,
}

pub(super) fn from_type(source: &str, target: &Target, ty: &TSType<'_>, set: &mut LiteralSet) {
    let member = match ty {
        TSType::TSUnionType(union) => {
            for member in &union.types {
                from_type(source, target, member, set);
            }
            return;
        }
        TSType::TSParenthesizedType(group) => {
            return from_type(source, target, &group.type_annotation, set);
        }
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(value) => text(value.value.as_str()),
            // `ts-literal-union` promises string literals only.
            _ if matches!(target, Target::Alias(_)) => Member::Unknown,
            TSLiteral::TemplateLiteral(template) => template_text(template),
            _ => Member::NotText,
        },
        TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSVoidKeyword(_)
        | TSType::TSNeverKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBigIntKeyword(_)
            if matches!(target, Target::StringUnion(_)) =>
        {
            Member::NotText
        }
        _ => Member::Unknown,
    };
    record(source, ty.span(), member, set);
}

pub(super) fn from_initializer(
    source: &str,
    target: &Target,
    init: Option<&Expression<'_>>,
    set: &mut LiteralSet,
) {
    match (target, init.map(unfrozen)) {
        (Target::Array(_), Some(Expression::ArrayExpression(array))) => {
            for element in &array.elements {
                record(
                    source,
                    element.span(),
                    array_member(element, value_text),
                    set,
                );
            }
        }
        (Target::ArrayProperty { property, .. }, Some(Expression::ArrayExpression(array))) => {
            for element in &array.elements {
                let member = array_member(element, |value| property_text(value, property));
                record(source, element.span(), member, set);
            }
        }
        (
            Target::Object(_) | Target::ObjectKeys(_) | Target::ObjectProperty { .. },
            Some(Expression::ObjectExpression(object)),
        ) => {
            for entry in &object.properties {
                record(source, entry.span(), object_member(target, entry), set);
            }
        }
        _ => {
            set.unsupported.insert(set.line);
        }
    }
}

fn array_member(
    element: &ArrayExpressionElement<'_>,
    read: impl Fn(&Expression<'_>) -> Member,
) -> Member {
    match element {
        ArrayExpressionElement::Elision(_) => Member::NotText,
        ArrayExpressionElement::SpreadElement(_) => Member::Unknown,
        element => element.as_expression().map_or(Member::Unknown, read),
    }
}

fn object_member(target: &Target, entry: &ObjectPropertyKind<'_>) -> Member {
    match (target, entry) {
        (Target::ObjectKeys(_), ObjectPropertyKind::ObjectProperty(entry)) => text(
            entry
                .key
                .static_name()
                .as_ref()
                .and_then(|key| key.as_str()),
        ),
        (Target::ObjectKeys(_), ObjectPropertyKind::MethodProperty(entry)) => text(
            entry
                .key
                .static_name()
                .as_ref()
                .and_then(|key| key.as_str()),
        ),
        (Target::ObjectProperty { property, .. }, ObjectPropertyKind::ObjectProperty(entry)) => {
            property_text(&entry.value, property)
        }
        (Target::Object(_), ObjectPropertyKind::ObjectProperty(entry))
            if !entry.key.is_computed() =>
        {
            match entry.value.get_inner_expression() {
                Expression::StringLiteral(value) => text(value.value.as_str()),
                _ => Member::Unknown,
            }
        }
        _ => Member::Unknown,
    }
}

/// The last entry wins in JavaScript, so a spread hides only what precedes it.
fn property_text(value: &Expression<'_>, property: &str) -> Member {
    let Expression::ObjectExpression(object) = unfrozen(value) else {
        return match value_text(value) {
            Member::Unknown => Member::Unknown,
            _ => Member::NotText,
        };
    };
    for entry in object.properties.iter().rev() {
        let (key, value) = match entry {
            ObjectPropertyKind::ObjectProperty(entry) => (&entry.key, Some(&entry.value)),
            ObjectPropertyKind::MethodProperty(entry) => (&entry.key, None),
            ObjectPropertyKind::SpreadProperty(_) => return Member::Unknown,
        };
        match key.static_name() {
            Some(key) if key == property => return value.map_or(Member::Unknown, value_text),
            Some(_) => {}
            None => return Member::Unknown,
        }
    }
    Member::NotText
}

fn value_text(value: &Expression<'_>) -> Member {
    match unfrozen(value) {
        Expression::StringLiteral(value) => text(value.value.as_str()),
        Expression::TemplateLiteral(template) => template_text(template),
        Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ClassExpression(_) => Member::NotText,
        Expression::Identifier(name) if name.name == "undefined" => Member::NotText,
        _ => Member::Unknown,
    }
}

/// `Object.freeze(value)` returns the value it is given.
fn unfrozen<'e, 'a>(value: &'e Expression<'a>) -> &'e Expression<'a> {
    let mut value = value.get_inner_expression();
    while let Expression::CallExpression(call) = value {
        let [argument] = call.arguments.as_slice() else {
            break;
        };
        let Some(argument) = argument
            .as_expression()
            .filter(|_| call.callee.is_specific_member_access("Object", "freeze"))
        else {
            break;
        };
        value = argument.get_inner_expression();
    }
    value
}

fn template_text(template: &TemplateLiteral<'_>) -> Member {
    text(
        template
            .single_quasi()
            .as_ref()
            .and_then(|value| value.as_str()),
    )
}

fn text(value: Option<&str>) -> Member {
    value.map_or(Member::Unknown, |value| Member::Text(value.to_owned()))
}

fn record(source: &str, span: Span, member: Member, set: &mut LiteralSet) {
    match member {
        Member::Text(value) => {
            set.values.insert(value);
        }
        Member::NotText => {}
        Member::Unknown => {
            set.unsupported.insert(line_number(source, span.start));
        }
    }
}
