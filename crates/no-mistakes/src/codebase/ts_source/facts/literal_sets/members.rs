use super::{returned::Helpers, LiteralSet, Target};
use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectPropertyKind, PropertyKey, TSLiteral, TSType,
    TemplateLiteral,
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
    helpers: &Helpers,
    init: Option<&Expression<'_>>,
    set: &mut LiteralSet,
) {
    match (target, init.map(|value| helpers.unwrap(value))) {
        (Target::Array(_), Some(Expression::ArrayExpression(array))) => {
            for element in &array.elements {
                record(
                    source,
                    element.span(),
                    array_member(element, |value| value_text(value, helpers)),
                    set,
                );
            }
        }
        (Target::ArrayProperty { property, .. }, Some(Expression::ArrayExpression(array))) => {
            for element in &array.elements {
                let member = array_member(element, |value| property_text(value, property, helpers));
                record(source, element.span(), member, set);
            }
        }
        (
            Target::Object(_) | Target::ObjectKeys(_) | Target::ObjectProperty { .. },
            Some(Expression::ObjectExpression(object)),
        ) => {
            for entry in &object.properties {
                record(
                    source,
                    entry.span(),
                    object_member(target, entry, helpers),
                    set,
                );
            }
        }
        // `declare const NAME: Type` lists nothing, like a missing declaration.
        (_, None) if !target.module_level_only() => {}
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

fn object_member(target: &Target, entry: &ObjectPropertyKind<'_>, helpers: &Helpers) -> Member {
    match (target, entry) {
        (Target::ObjectKeys(_), ObjectPropertyKind::ObjectProperty(entry)) => key_text(&entry.key),
        (Target::ObjectKeys(_), ObjectPropertyKind::MethodProperty(entry)) => key_text(&entry.key),
        (Target::ObjectProperty { property, .. }, ObjectPropertyKind::ObjectProperty(entry)) => {
            property_text(&entry.value, property, helpers)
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
fn property_text(value: &Expression<'_>, property: &str, helpers: &Helpers) -> Member {
    let Expression::ObjectExpression(object) = helpers.unwrap(value) else {
        return match value_text(value, helpers) {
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
            Some(key) if key == property => {
                return value.map_or(Member::Unknown, |value| value_text(value, helpers));
            }
            Some(_) => {}
            None => return Member::Unknown,
        }
    }
    Member::NotText
}

fn value_text(value: &Expression<'_>, helpers: &Helpers) -> Member {
    match helpers.unwrap(value) {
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
        Expression::UnaryExpression(unary) if !unary.operator.is_typeof() => Member::NotText,
        _ => Member::Unknown,
    }
}

fn key_text(key: &PropertyKey<'_>) -> Member {
    text(key.static_name().as_ref().and_then(|key| key.as_str()))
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
