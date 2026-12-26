use super::Evidence;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl<'a> Evidence<'_, 'a> {
    /// Dynamic keys can select any value, including a reference back to the map.
    pub(in super::super) fn possible(&self, object: &ObjectExpression<'a>) -> Option<u32> {
        if self.active.contains(&object.span.start) || self.active.len() >= 32 {
            return None;
        }
        let mut child = Self::new(self.program, self.bindings, self.written);
        child.locals.clone_from(&self.locals);
        child.changes.clone_from(&self.changes);
        child.active.clone_from(&self.active);
        child.active.insert(object.span.start);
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
}
