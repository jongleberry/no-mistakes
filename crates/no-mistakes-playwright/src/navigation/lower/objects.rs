use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, FileNavigation, Key, Text, UNKNOWN};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectMethodKind,
    ObjectPropertyKind, PropertyKey, TSEnumDeclaration, TSEnumMemberName, TSType, TSTypeName,
};

impl<'a> Lowerer<'_> {
    pub(super) fn array(&mut self, array: &ArrayExpression<'a>) -> ExprId {
        let items = self.list(&array.elements, |lowerer, element| {
            Some(match element {
                ArrayExpressionElement::SpreadElement(spread) => {
                    let value = lowerer.expression(&spread.argument);
                    lowerer.push(Expr::Spread(value))
                }
                ArrayExpressionElement::Elision(_) => lowerer.push(Expr::Undefined),
                element => lowerer.expression(element.to_expression()),
            })
        });
        self.push(Expr::Array(items))
    }

    pub(super) fn object(&mut self, object: &ObjectExpression<'a>) -> ExprId {
        let mut properties = Vec::with_capacity(object.properties.len());
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    properties.push((Key::Spread, self.expression(&spread.argument)));
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = self.expression(&property.value);
                    properties.push((self.key(&property.key), value));
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    let key = match (method.kind, self.key(&method.key)) {
                        (ObjectMethodKind::Set, Key::Named(name)) => Key::Setter(name),
                        (ObjectMethodKind::Set, _) => Key::Setter(Text::ANY_MEMBER),
                        (ObjectMethodKind::Get, Key::Named(name)) => Key::Getter(name),
                        (_, key) => key,
                    };
                    let function = self.function(&method.value).unwrap_or(UNKNOWN);
                    properties.push((key, function));
                }
            }
        }
        sort_properties(&self.file, &mut properties);
        let properties = self.file.push_properties(properties);
        self.push(Expr::Object(properties))
    }

    fn key(&mut self, key: &PropertyKey<'a>) -> Key {
        match static_property_key_name(key) {
            Some(name) => Key::Named(self.text(&name)),
            None => Key::Computed,
        }
    }

    pub(super) fn enumeration(&mut self, declaration: &TSEnumDeclaration<'a>) -> ExprId {
        let mut members: Vec<_> = declaration
            .body
            .members
            .iter()
            .map(|member| {
                let key = match &member.id {
                    TSEnumMemberName::Identifier(name) => Key::Named(self.text(name.name.as_str())),
                    TSEnumMemberName::String(name) | TSEnumMemberName::ComputedString(name) => {
                        Key::Named(self.text(&js_literal(name)))
                    }
                    TSEnumMemberName::ComputedTemplateString(_) => Key::Computed,
                };
                let value = member
                    .initializer
                    .as_ref()
                    .map_or(UNKNOWN, |value| self.expression(value));
                (key, value)
            })
            .collect();
        sort_properties(&self.file, &mut members);
        let members = self.file.push_properties(members);
        self.push(Expr::Object(members))
    }

    pub(super) fn typed_as(&mut self, value: ExprId, target: &TSType<'a>) -> ExprId {
        match self.type_name(target) {
            Some(name) => self.push(Expr::Typed(value, name)),
            None => value,
        }
    }

    pub(super) fn type_name(&mut self, target: &TSType<'a>) -> Option<ExprId> {
        match target {
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(name) if name.name != "const" => {
                    Some(self.read(name.name.as_str()))
                }
                TSTypeName::QualifiedName(name) => match &name.left {
                    TSTypeName::IdentifierReference(namespace) => {
                        let namespace = self.read(namespace.name.as_str());
                        let name = self.text(name.right.name.as_str());
                        Some(self.push(Expr::Member(namespace, name)))
                    }
                    _ => None,
                },
                _ => None,
            },
            TSType::TSUnionType(union) => {
                let names = self.list(&union.types, Self::type_name);
                (!self.file.list(names).is_empty()).then(|| self.push(Expr::Union(names)))
            }
            TSType::TSParenthesizedType(inner) => self.type_name(&inner.type_annotation),
            _ => None,
        }
    }
}

fn sort_properties(file: &FileNavigation, properties: &mut [(Key, ExprId)]) {
    properties.sort_unstable_by(|(left, _), (right, _)| {
        let key = |prop| match prop {
            Key::Named(name) | Key::Getter(name) => (0u8, file.text(name)),
            Key::Computed => (1u8, ""),
            Key::Spread => (2u8, ""),
            Key::Setter(name) => (3u8, file.text(name)),
        };
        key(*left).cmp(&key(*right))
    });
}
