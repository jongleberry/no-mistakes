//! JSX uses of components, and `children` spread onto them.

use super::bindings::module_symbol;
use super::facts::{Item, Target, Use};
use super::props::{self, Ancestor, ChildrenProp, UnanalyzableReason};
use super::Collector;
use oxc_ast::ast::{
    JSXElementName, JSXMemberExpressionObject, JSXOpeningElement, JSXSpreadAttribute,
};

impl<'a> Collector<'_, '_, 'a> {
    /// Inspect an element's `children` prop or spread when no JSX children are given.
    pub(super) fn handle_children_prop(
        &mut self,
        opening: &JSXOpeningElement<'a>,
        through: Option<Ancestor>,
        child_wrapped: bool,
        reported_opening: bool,
        interactive_opening: bool,
    ) -> (Option<usize>, Option<u32>) {
        if let Some(outer) = through {
            match props::children_prop(opening) {
                ChildrenProp::Absent => (None, None),
                ChildrenProp::Spread(spread) => {
                    self.spread_children(
                        opening.span.start,
                        spread,
                        outer,
                        reported_opening,
                        interactive_opening,
                    );
                    (None, None)
                }
                ChildrenProp::Attribute(index, attr) => {
                    self.wrapped_in_control = child_wrapped;
                    self.children_attribute(attr, through);
                    (Some(index), None)
                }
            }
        } else if child_wrapped {
            match props::children_prop(opening) {
                ChildrenProp::Absent => (None, None),
                ChildrenProp::Spread(spread) => {
                    let spent = if self.carries(&spread.argument) {
                        self.mark_wrapped_children(opening.span.start);
                        Some(spread.span.start)
                    } else {
                        None
                    };
                    (None, spent)
                }
                ChildrenProp::Attribute(index, attr) => {
                    self.wrapped_in_control = true;
                    self.children_attribute(attr, None);
                    (Some(index), None)
                }
            }
        } else {
            (None, None)
        }
    }
    /// Start collecting what this element passes to a component it names.
    ///
    /// Inside a native control the component is already unanalyzable there.
    pub(super) fn component_use(
        &mut self,
        opening: &JSXOpeningElement<'_>,
        ancestor: Option<Ancestor>,
    ) -> Option<Ancestor> {
        let followable = matches!(ancestor, None | Some(Ancestor::Deferred(_)));
        let target = self.target(&opening.name, followable)?;
        self.facts.uses.push(Use {
            target,
            items: Vec::new(),
        });
        Some(Ancestor::Deferred(self.facts.uses.len() - 1))
    }

    /// The component `name` renders. A form that cannot be followed is kept
    /// as a value use, so the component it may render keeps its advisory.
    fn target(&mut self, name: &JSXElementName<'_>, followable: bool) -> Option<Target> {
        match name {
            JSXElementName::IdentifierReference(id) if followable => {
                module_symbol(self.scoping, id)?;
                let name = id.name.as_str();
                Some(match self.facts.imports.get(name) {
                    Some((source, imported)) => Target::Import(source.clone(), imported.clone()),
                    None => Target::Local(name.to_owned()),
                })
            }
            JSXElementName::MemberExpression(member) => {
                let mut object = &member.object;
                let mut nested = false;
                while let JSXMemberExpressionObject::MemberExpression(inner) = object {
                    object = &inner.object;
                    nested = true;
                }
                let JSXMemberExpressionObject::IdentifierReference(object) = object else {
                    return None;
                };
                module_symbol(self.scoping, object)?;
                let (source, imported) = self.resolve_import(object.name.as_str())?;
                if nested {
                    self.facts.values.insert(Target::Import(source, imported));
                    return None;
                }
                let property = member.property.name.to_string();
                let target = match imported.as_str() {
                    "*" => Target::Import(source, property),
                    _ => Target::Member(source, imported, property),
                };
                followable.then_some(target)
            }
            _ => None,
        }
    }

    /// An element without JSX children whose spread may supply them.
    pub(super) fn spread_children(
        &mut self,
        offset: u32,
        spread: &JSXSpreadAttribute<'_>,
        outer: Ancestor,
        reported_opening: bool,
        interactive_opening: bool,
    ) {
        let forwarded = self
            .owner
            .as_ref()
            .is_some_and(|owner| owner.own.carries_children(&spread.argument, self.scoping));
        if let (true, Ancestor::Deferred(index)) = (forwarded, outer) {
            if self.wrapped_in_control {
                self.mark_wrapped_children(offset);
                return;
            }
            let target = self.facts.uses[index].target.clone();
            if let Some(owner) = &self.owner {
                let component = self.facts.components.entry(owner.name.clone()).or_default();
                component.forwards.push(target);
            }
            return;
        }
        if !reported_opening {
            let reason = UnanalyzableReason::ChildSpread(
                no_mistakes_rule_kernel::text::source_excerpt(spread.span.source_text(self.source)),
            );
            let item = if interactive_opening {
                Item::UnanalyzableUnlessInteractive(reason)
            } else {
                Item::Unanalyzable(reason)
            };
            self.record(offset, item, outer);
        }
    }
}
