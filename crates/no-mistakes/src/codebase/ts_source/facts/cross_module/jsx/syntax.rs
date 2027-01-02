use super::{
    AstKind, Attribute, Collector, Expression, GetSpan, IdentifierReference, JSXAttributeItem,
    JSXAttributeName, JSXElementName, JSXMemberExpressionObject, JSXOpeningElement,
    ObjectExpression, ObjectMethodKind, ObjectPropertyKind, Shape, Site, SymbolId, Tag,
};

impl Collector<'_, '_> {
    pub(super) fn site(&self, opening: &JSXOpeningElement<'_>) -> Site {
        Site {
            tag: self.tag(&opening.name),
            name: opening
                .name
                .span()
                .source_text(self.semantic.source_text())
                .to_owned(),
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
                        value: no_mistakes_rule_kernel::text::source_excerpt(
                            spread
                                .argument
                                .span()
                                .source_text(self.semantic.source_text()),
                        ),
                        shape: self.jsx_spread(&spread.argument),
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
            matches!(
                property,
                ObjectPropertyKind::MethodProperty(property)
                    if property.kind == ObjectMethodKind::Get
            )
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
                    ObjectPropertyKind::MethodProperty(property) => {
                        if property.kind != ObjectMethodKind::Method {
                            Attribute::Unknown
                        } else {
                            property
                                .key
                                .static_name()
                                .and_then(|key| key.as_str().map(str::to_owned))
                                .map_or(Attribute::Unknown, Attribute::Key)
                        }
                    }
                    ObjectPropertyKind::SpreadProperty(spread) => Attribute::Spread {
                        offset: spread.span.start,
                        value: String::new(),
                        shape: self.jsx_spread(&spread.argument),
                    },
                })
                .collect(),
        )
    }

    pub(super) fn binding(&self, identifier: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(identifier.reference_id.get()?)
            .symbol_id()
    }

    pub(super) fn spread_only_binding(&self, binding: SymbolId, require_render_site: bool) -> bool {
        self.references_safe(binding, require_render_site, false)
    }

    pub(super) fn stable_object(&self, binding: SymbolId) -> bool {
        let scopes = self.semantic.scoping();
        !scopes.root_scope_flags().contains_direct_eval()
            && scopes.symbol_redeclarations(binding).is_empty()
            && self.references_safe(binding, false, true)
    }

    fn references_safe(
        &self,
        binding: SymbolId,
        require_render_site: bool,
        allow_reads: bool,
    ) -> bool {
        let nodes = self.semantic.nodes();
        self.semantic
            .scoping()
            .get_resolved_references(binding)
            .all(|reference| {
                let mut node = reference.node_id();
                loop {
                    let parent = nodes.parent_id(node);
                    match nodes.kind(parent) {
                        AstKind::StaticMemberExpression(_) if allow_reads => {
                            if let AstKind::CallExpression(call) = nodes.parent_kind(parent) {
                                return call.callee.span() != nodes.kind(parent).span();
                            }
                            return matches!(
                                nodes.parent_kind(parent),
                                AstKind::VariableDeclarator(_)
                                    | AstKind::SpreadElement(_)
                                    | AstKind::ObjectProperty(_)
                                    | AstKind::JSXExpressionContainer(_)
                                    | AstKind::ConditionalExpression(_)
                                    | AstKind::ArrayExpression(_)
                                    | AstKind::StaticMemberExpression(_)
                                    | AstKind::ComputedMemberExpression(_)
                            );
                        }
                        // Testing the binding for truthiness cannot expose it
                        // to a writer. Returning it from either arm can.
                        AstKind::ConditionalExpression(choice) if allow_reads => {
                            return choice.test.span() == nodes.kind(node).span();
                        }
                        AstKind::JSXSpreadAttribute(spread) => {
                            return !require_render_site
                                || self.facts.forwarding_spreads.get(&spread.span.start)
                                    == Some(&binding);
                        }
                        AstKind::SpreadElement(_) => {
                            node = nodes.parent_id(parent);
                            if !matches!(nodes.kind(node), AstKind::ObjectExpression(_)) {
                                return false;
                            }
                            if !require_render_site {
                                return true;
                            }
                        }
                        AstKind::ParenthesizedExpression(_)
                        | AstKind::TSAsExpression(_)
                        | AstKind::TSSatisfiesExpression(_)
                        | AstKind::TSNonNullExpression(_) => node = parent,
                        _ => return false,
                    }
                }
            })
    }

    pub(super) fn line(&self, item: &impl GetSpan) -> u32 {
        self.line_breaks
            .partition_point(|offset| *offset < item.span().start) as u32
            + 1
    }
}
