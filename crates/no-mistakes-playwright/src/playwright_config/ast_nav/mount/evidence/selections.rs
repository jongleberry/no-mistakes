use super::Evidence;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl<'a> Evidence<'_, 'a> {
    pub(in super::super) fn possible_element(
        &self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
    ) -> Option<u32> {
        let child = self.branch(array.span.start)?;
        array.elements.iter().find_map(|item| match item {
            oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => Some(spread.span.start),
            _ => child.result(item.as_expression()?),
        })
    }

    /// Dynamic keys can select any value, including a reference back to the map.
    pub(in super::super) fn possible(&self, object: &ObjectExpression<'a>) -> Option<u32> {
        let child = self.branch(object.span.start)?;

        object
            .properties
            .iter()
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(entry) => child.result(&entry.value),
                ObjectPropertyKind::MethodProperty(method) => method
                    .value
                    .body
                    .as_deref()
                    .and_then(|body| child.block(body)),
                ObjectPropertyKind::SpreadProperty(spread) => Some(spread.span.start),
            })
    }
    fn branch(&self, start: u32) -> Option<Self> {
        if self.active.contains(&start) || self.active.len() >= 32 {
            return None;
        }
        let mut child = Self::new(self.program, self.bindings, self.written);
        child.locals.clone_from(&self.locals);
        child.changes.clone_from(&self.changes);
        child.active.clone_from(&self.active);
        child.active.insert(start);
        Some(child)
    }
}
