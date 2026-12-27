use super::Evidence;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl<'a> Evidence<'_, 'a> {
    pub(in super::super) fn possible_element(
        &self,
        array: &oxc_ast::ast::ArrayExpression<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        let child = self.branch(array.span.start)?;
        array.elements.iter().find_map(|item| match item {
            oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => Some(spread.span.start),
            _ => child.at(item.as_expression()?, keys),
        })
    }

    /// Dynamic keys can select any value, including a reference back to the map.
    pub(in super::super) fn possible(
        &self,
        object: &ObjectExpression<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        let child = self.branch(object.span.start)?;

        object
            .properties
            .iter()
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(entry) => child.at(&entry.value, keys),
                ObjectPropertyKind::MethodProperty(method) => method
                    .value
                    .body
                    .as_deref()
                    .and_then(|body| child.block(body)),
                ObjectPropertyKind::SpreadProperty(spread) => Some(spread.span.start),
            })
    }
    pub(super) fn return_evidence(&mut self, value: &super::Expression<'a>) {
        self.location = self
            .location
            .or_else(|| self.scoped_selection(value, &self.return_keys));
    }

    pub(in super::super) fn named_selection(
        &self,
        name: &str,
        keys: &[Option<String>],
    ) -> Option<u32> {
        let body = self
            .functions
            .get(name)
            .and_then(|f| f.body.as_deref())
            .or_else(|| {
                super::super::declarations::find(self.program, Some(name))?
                    .body
                    .as_deref()
            })?;
        self.selected_block(body, keys)
    }

    pub(in super::super) fn at(
        &self,
        value: &super::Expression<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        if keys.is_empty() {
            return self.result(value);
        }
        let mut evidence = None;
        let selected = super::super::members::with_keys(
            self,
            value,
            self.bindings,
            self.written,
            &mut evidence,
            keys.to_vec(),
        );
        evidence.or_else(|| self.result(selected?))
    }

    pub(in super::super) fn alternatives(
        &self,
        value: &super::Expression<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        use oxc_ast::ast::{ArrowFunctionBody, Expression};
        use oxc_span::GetSpan;
        let child = self.branch(value.span().start)?;
        match value {
            Expression::ArrowFunctionExpression(arrow) => {
                return match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => child.selected_block(body, keys),
                    body => child.at(body.as_expression()?, keys),
                }
            }
            Expression::FunctionExpression(function) => {
                return child.selected_block(function.body.as_deref()?, keys)
            }
            _ => {}
        }
        let mut choices = Vec::new();
        if let Some(start) = self.expand(value, &mut choices, keys) {
            return Some(start);
        }
        choices
            .into_iter()
            .find_map(|candidate| child.at(candidate, keys))
    }

    pub(in super::super) fn branch(&self, start: u32) -> Option<Self> {
        if self.active.contains(&start) || self.active.len() >= 32 {
            return None;
        }
        let mut child = Self::new(self.program, self.bindings, self.written);
        child.locals.clone_from(&self.locals);
        child.changes.clone_from(&self.changes);
        child.functions.clone_from(&self.functions);
        child.active.clone_from(&self.active);
        child.active.insert(start);
        Some(child)
    }
}
