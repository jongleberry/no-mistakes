use oxc_ast::ast::{Expression, Function, ReturnStatement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

use super::super::{binding_identifier_name, lookup, Property};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Evidence<'b, 'a> {
    bindings: &'b BTreeMap<String, &'a Expression<'a>>,
    written: &'b BTreeSet<String>,
    locals: BTreeMap<String, Option<u32>>,
    pub(super) location: Option<u32>,
}

impl<'b, 'a> Evidence<'b, 'a> {
    pub(super) fn new(
        bindings: &'b BTreeMap<String, &'a Expression<'a>>,
        written: &'b BTreeSet<String>,
    ) -> Self {
        Self {
            bindings,
            written,
            locals: BTreeMap::new(),
            location: None,
        }
    }

    pub(super) fn result(&self, value: &Expression<'a>) -> Option<u32> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            match value.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    if !matches!(lookup(object, self.bindings, "basePath"), Property::Absent) {
                        return Some(object.span.start);
                    }
                }
                Expression::Identifier(id) => {
                    if let Some(start) = self.locals.get(id.name.as_str()) {
                        if let Some(start) = start {
                            return Some(*start);
                        }
                        continue;
                    }
                    if self.written.contains(id.name.as_str()) {
                        return Some(id.span.start);
                    }
                    if seen.insert(id.name.as_str()) {
                        pending.extend(self.bindings.get(id.name.as_str()).copied());
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    pending.extend([&choice.consequent, &choice.alternate]);
                }
                Expression::LogicalExpression(choice) => {
                    pending.extend([&choice.left, &choice.right]);
                }
                Expression::CallExpression(call) => {
                    if let Some(first) = call.arguments.first() {
                        pending.extend(first.as_expression());
                    } else {
                        pending.push(&call.callee);
                    }
                }
                Expression::ArrowFunctionExpression(arrow) => {
                    pending.extend(arrow.body.as_expression());
                }
                _ => {}
            }
        }
        None
    }
}

impl<'a> Visit<'a> for Evidence<'_, 'a> {
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_semantic::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let (Some(name), Some(value)) = (binding_identifier_name(&decl.id), &decl.init) {
            self.locals.insert(name.to_owned(), self.result(value));
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &oxc_ast::ast::AssignmentExpression<'a>) {
        if let Some(member) = assignment.left.as_member_expression() {
            if let Expression::Identifier(id) = member.object().get_inner_expression() {
                if member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .is_none_or(|key| key == "basePath")
                {
                    self.locals
                        .insert(id.name.to_string(), Some(member.span().start));
                }
            }
        }
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(value) = &ret.argument {
            self.location = self.location.or_else(|| self.result(value));
        }
    }
}
