//! JSX uses of components, and `children` handed on without a JSX position.

use super::facts::{Item, Target, Use};
use super::props::{Ancestor, UnanalyzableReason};
use super::Collector;
use oxc_ast::ast::{
    Expression, JSXElementName, JSXMemberExpressionObject, JSXOpeningElement, JSXSpreadAttribute,
};

impl Collector {
    /// Start collecting what this element passes to a component it names.
    ///
    /// Inside a native control the component is already unanalyzable there.
    pub(super) fn component_use(
        &mut self,
        opening: &JSXOpeningElement<'_>,
        ancestor: Option<Ancestor>,
    ) -> Option<Ancestor> {
        if !matches!(ancestor, None | Some(Ancestor::Deferred(_))) {
            return None;
        }
        let target = self.target(&opening.name)?;
        self.facts.uses.push(Use {
            target,
            items: Vec::new(),
        });
        Some(Ancestor::Deferred(self.facts.uses.len() - 1))
    }

    fn target(&self, name: &JSXElementName<'_>) -> Option<Target> {
        match name {
            JSXElementName::IdentifierReference(id) if self.names.stable(&id.name) => {
                let name = id.name.as_str();
                Some(match self.facts.imports.get(name) {
                    Some((source, imported)) => Target::Import(source.clone(), imported.clone()),
                    None => Target::Local(name.to_owned()),
                })
            }
            JSXElementName::MemberExpression(member) => {
                let JSXMemberExpressionObject::IdentifierReference(object) = &member.object else {
                    return None;
                };
                let (source, imported) = self.facts.imports.get(object.name.as_str())?;
                (imported == "*" && self.names.stable(&object.name)).then(|| {
                    Target::Import(source.clone(), member.property.name.to_string())
                })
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
    ) {
        let forwarded = self
            .owner
            .as_ref()
            .is_some_and(|owner| owner.own.carries_children(&spread.argument));
        if let (true, Ancestor::Deferred(index)) = (forwarded, outer) {
            let target = self.facts.uses[index].target.clone();
            if let Some(owner) = &self.owner {
                let component = self.facts.components.entry(owner.name.clone()).or_default();
                component.forwards.push(target);
            }
            return;
        }
        if !reported_opening {
            let item = Item::Unanalyzable(UnanalyzableReason::ChildSpread);
            self.record(offset, item, outer);
        }
    }

    /// `return children` renders them with no control around them.
    pub(super) fn returned_children(&mut self, argument: Option<&Expression<'_>>) {
        let Some(owner) = &self.owner else {
            return;
        };
        if argument.is_some_and(|value| owner.own.is_children(value.get_inner_expression())) {
            let component = self.facts.components.entry(owner.name.clone()).or_default();
            component.outside = true;
        }
    }
}
