use super::ModuleSpan;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceObject {
    pub span: ModuleSpan,
    pub properties: Vec<SourceProperty>,
    pub unknown_keys: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceProperty {
    pub span: ModuleSpan,
    pub key: Option<String>,
    pub value: PropertyValue,
    pub effective: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum PropertyValue {
    Boolean(bool),
    String(String),
    Unknown,
    Spread,
}

impl From<&ObjectExpression<'_>> for SourceObject {
    fn from(obj: &ObjectExpression<'_>) -> Self {
        let mut seen = crate::fx::FxHashSet::default();
        let mut unknown_keys = false;
        let mut properties = Vec::with_capacity(obj.properties.len());
        // Only the last known write after every unknown key can prove a value.
        for item in obj.properties.iter().rev() {
            let (key, value) = match item {
                ObjectPropertyKind::SpreadProperty(_) => (None, PropertyValue::Spread),
                ObjectPropertyKind::MethodProperty(prop) => (
                    crate::ast::property_key_name(&prop.key).map(|key| key.into_owned()),
                    PropertyValue::Unknown,
                ),
                ObjectPropertyKind::ObjectProperty(prop) => {
                    let key = crate::ast::property_key_name(&prop.key).map(|key| key.into_owned());
                    // A colon-form prototype setter creates no own property.
                    if key.as_deref() == Some("__proto__")
                        && !prop.key.is_computed()
                        && !prop.shorthand
                    {
                        continue;
                    }
                    let value = match prop.value.get_inner_expression() {
                        Expression::BooleanLiteral(b) => PropertyValue::Boolean(b.value),
                        Expression::StringLiteral(s) => {
                            PropertyValue::String(crate::ast::js_literal(s).into_owned())
                        }
                        _ => PropertyValue::Unknown,
                    };
                    (key, value)
                }
            };
            let effective = !unknown_keys && key.as_ref().is_some_and(|k| seen.insert(k.clone()));
            unknown_keys |= key.is_none();
            properties.push(SourceProperty {
                span: item.span().into(),
                key,
                value,
                effective,
            });
        }
        properties.reverse();
        Self {
            span: obj.span.into(),
            properties,
            unknown_keys,
        }
    }
}
