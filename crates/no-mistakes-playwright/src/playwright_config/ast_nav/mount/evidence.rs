use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, Function, ReturnStatement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

use super::super::{binding_identifier_name, lookup, Property};
use std::collections::{BTreeMap, BTreeSet};

mod factories;
pub(super) struct Evidence<'b, 'a> {
    program: &'a oxc_ast::ast::Program<'a>,
    active: BTreeSet<u32>,
    bindings: &'b BTreeMap<String, &'a Expression<'a>>,
    written: &'b BTreeSet<String>,
    locals: BTreeMap<String, Option<u32>>,
    aliases: BTreeMap<String, BTreeSet<String>>,
    pub(super) location: Option<u32>,
}

impl<'b, 'a> Evidence<'b, 'a> {
    pub(super) fn new(
        program: &'a oxc_ast::ast::Program<'a>,
        bindings: &'b BTreeMap<String, &'a Expression<'a>>,
        written: &'b BTreeSet<String>,
    ) -> Self {
        Self {
            program,
            active: BTreeSet::new(),
            bindings,
            written,
            locals: BTreeMap::new(),
            aliases: BTreeMap::new(),
            location: None,
        }
    }

    // Branches can produce several values for one local. Keep evidence
    // from any reaching assignment and track objects shared by aliases.
    fn bind(&mut self, name: &str, value: &Expression<'a>) {
        let start = self.result(value);
        let local = self.locals.entry(name.to_owned()).or_default();
        *local = local.or(start);
        if let Expression::Identifier(other) = value.get_inner_expression() {
            let other = other.name.as_str();
            for (left, right) in [(name, other), (other, name)] {
                self.aliases
                    .entry(left.to_owned())
                    .or_default()
                    .insert(right.to_owned());
            }
        }
    }

    fn write(&mut self, name: &str, start: u32) {
        let mut pending = vec![name];
        let mut seen = BTreeSet::new();
        while let Some(current) = pending.pop() {
            if seen.insert(current) {
                self.locals.insert(current.to_owned(), Some(start));
                if let Some(aliases) = self.aliases.get(current) {
                    pending.extend(aliases.iter().map(String::as_str));
                }
            }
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
                        if let Some(expr) = self.bindings.get(id.name.as_str()) {
                            pending.push(expr);
                        } else if let Some(start) = self.declared(id.name.as_str()) {
                            return Some(start);
                        }
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    pending.extend([&choice.consequent, &choice.alternate]);
                }
                Expression::LogicalExpression(choice) => {
                    pending.extend([&choice.left, &choice.right]);
                }
                Expression::AssignmentExpression(assignment) => pending.push(&assignment.right),
                Expression::SequenceExpression(sequence) => {
                    pending.extend(sequence.expressions.last());
                }
                Expression::AwaitExpression(wait) => pending.push(&wait.argument),
                Expression::CallExpression(call) if object_assign(call) => {
                    pending.extend(call.arguments.iter().filter_map(|arg| arg.as_expression()));
                }
                Expression::CallExpression(call) => {
                    if let Some(first) = call.arguments.first() {
                        pending.extend(first.as_expression());
                    } else {
                        pending.push(&call.callee);
                    }
                }
                Expression::ArrowFunctionExpression(arrow) => {
                    if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                        if let Some(start) = self.block(body) {
                            return Some(start);
                        }
                    } else {
                        pending.extend(arrow.body.as_expression());
                    }
                }
                Expression::FunctionExpression(function) => {
                    if let Some(start) = function.body.as_deref().and_then(|body| self.block(body))
                    {
                        return Some(start);
                    }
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
            self.bind(name, value);
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.visit_expression(&assignment.right);
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            self.bind(id.name.as_str(), &assignment.right);
        } else if let Some(member) = assignment.left.as_member_expression() {
            if let Expression::Identifier(id) = member.object().get_inner_expression() {
                if member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .is_none_or(|key| key == "basePath")
                {
                    self.write(id.name.as_str(), member.span().start);
                }
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if object_assign(call) {
            if let Some(Expression::Identifier(target)) =
                call.arguments.first().and_then(|arg| arg.as_expression())
            {
                for value in call
                    .arguments
                    .iter()
                    .skip(1)
                    .filter_map(|arg| arg.as_expression())
                {
                    if let Some(start) = self.result(value) {
                        self.write(target.name.as_str(), start);
                    }
                }
            }
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(value) = &ret.argument {
            self.location = self.location.or_else(|| self.result(value));
        }
    }
}

pub(super) fn object_assign(call: &CallExpression<'_>) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == "assign" && matches!(member.object.get_inner_expression(), Expression::Identifier(id) if id.name == "Object"))
}
