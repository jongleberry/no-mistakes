use super::*;

impl Collector<'_, '_> {
    pub(super) fn site(&self, opening: &JSXOpeningElement<'_>) -> Site {
        Site {
            tag: self.tag(&opening.name),
            line: self.line(opening),
            attrs: opening
                .attributes
                .iter()
                .filter_map(|item| match item {
                    JSXAttributeItem::Attribute(attr) => match &attr.name {
                        JSXAttributeName::Identifier(id) => {
                            Some(Attribute::Key(id.name.to_string()))
                        }
                        JSXAttributeName::NamespacedName(_) => None,
                    },
                    JSXAttributeItem::SpreadAttribute(spread) => Some(Attribute::Spread {
                        offset: spread.span.start,
                        shape: self.shape(&spread.argument),
                    }),
                })
                .collect(),
        }
    }

    fn tag(&self, name: &JSXElementName<'_>) -> Tag {
        match name {
            JSXElementName::Identifier(id) => Tag::Intrinsic(id.name.to_string()),
            JSXElementName::IdentifierReference(id) => self
                .binding(id)
                .map_or(Tag::Unknown, |binding| Tag::Component(binding, None)),
            JSXElementName::MemberExpression(member) => match &member.object {
                JSXMemberExpressionObject::IdentifierReference(id) => {
                    self.binding(id).map_or(Tag::Unknown, |binding| {
                        Tag::Component(binding, Some(member.property.name.to_string()))
                    })
                }
                _ => Tag::Unknown,
            },
            _ => Tag::Unknown,
        }
    }

    pub(super) fn shape(&self, expression: &Expression<'_>) -> Shape {
        match expression.get_inner_expression() {
            Expression::Identifier(id) => self.binding(id).map_or(Shape::Unknown, Shape::Binding),
            Expression::ObjectExpression(object) => self.object_shape(object),
            _ => Shape::Unknown,
        }
    }

    fn object_shape(&self, object: &ObjectExpression<'_>) -> Shape {
        if object.properties.iter().any(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(prop) if prop.kind != PropertyKind::Init)
        }) {
            return Shape::Unknown;
        }
        Shape::Object(
            object
                .properties
                .iter()
                .map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => property
                        .key
                        .static_name()
                        .and_then(|key| key.as_str().map(str::to_owned))
                        .map_or(Attribute::Unknown, Attribute::Key),
                    ObjectPropertyKind::SpreadProperty(spread) => Attribute::Spread {
                        offset: spread.span.start,
                        shape: self.shape(&spread.argument),
                    },
                })
                .collect(),
        )
    }

    fn binding(&self, identifier: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(identifier.reference_id.get()?)
            .symbol_id()
    }

    pub(super) fn line(&self, item: &impl GetSpan) -> u32 {
        self.line_breaks
            .partition_point(|offset| *offset < item.span().start) as u32
            + 1
    }
}
