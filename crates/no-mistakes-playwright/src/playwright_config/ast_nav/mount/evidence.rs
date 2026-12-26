use super::super::{binding_identifier_name, lookup, Property};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, Function, ReturnStatement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
mod factories;
mod local_writes;
mod results;
mod scopes;
mod selections;
pub(super) struct Evidence<'b, 'a> {
    program: &'a oxc_ast::ast::Program<'a>,
    return_keys: Vec<Option<String>>,
    active: BTreeSet<u32>,
    functions: factories::Functions<'a>,
    scopes: Vec<scopes::Frame<'a>>,
    changes: local_writes::Writes,
    replacements: Vec<(&'a str, &'a Expression<'a>)>,
    bindings: &'b BTreeMap<String, &'a Expression<'a>>,
    written: &'b MountWrites,
    locals: BTreeMap<String, Option<u32>>,
    aliases: BTreeMap<String, BTreeSet<String>>,
    pub(super) location: Option<u32>,
}

impl<'b, 'a> Evidence<'b, 'a> {
    pub(super) fn new(
        program: &'a oxc_ast::ast::Program<'a>,
        bindings: &'b BTreeMap<String, &'a Expression<'a>>,
        written: &'b MountWrites,
    ) -> Self {
        Self {
            program,
            return_keys: Vec::new(),
            active: BTreeSet::new(),
            functions: Default::default(),
            scopes: Vec::new(),
            changes: Default::default(),
            replacements: Vec::new(),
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
        let start = self.scoped_result(value);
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
        let mut selections = BTreeSet::new();
        while let Some(value) = pending.pop() {
            if let Some(start) = super::commonjs::module_load(value).or_else(|| self.changed(value))
            {
                return Some(start);
            }
            match value.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    if !matches!(lookup(object, self.bindings, "basePath"), Property::Absent) {
                        return Some(object.span.start);
                    }
                }
                Expression::Identifier(id) => {
                    if let Some(start) = self.identifier(id, &mut seen, &mut pending) {
                        return Some(start);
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
                member @ (Expression::StaticMemberExpression(_)
                | Expression::ComputedMemberExpression(_)) => {
                    if selections.insert(member.span().end) {
                        let mut evidence = None;
                        pending.extend(super::members::selected(
                            self,
                            member,
                            self.bindings,
                            self.written,
                            &mut evidence,
                        ));
                        if evidence.is_some() {
                            return evidence;
                        }
                    }
                }
                expression => self.expand(expression, &mut pending),
            }
        }
        None
    }
}

impl<'a> Visit<'a> for Evidence<'_, 'a> {
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_semantic::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn enter_node(&mut self, node: oxc_ast::AstKind<'a>) {
        if let oxc_ast::AstKind::BlockStatement(block) = node {
            self.enter_block(&block.body);
        }
    }

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let (Some(name), Some(value)) = (binding_identifier_name(&decl.id), &decl.init) {
            self.bind(name, value);
        }
    }

    fn leave_node(&mut self, node: oxc_ast::AstKind<'a>) {
        if matches!(node, oxc_ast::AstKind::BlockStatement(_)) {
            self.exit_block();
        }
        if let oxc_ast::AstKind::VariableDeclaration(vars) = node {
            self.function_vars(vars);
        }
        let oxc_ast::AstKind::AssignmentExpression(assignment) = node else {
            return;
        };
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            self.bind(id.name.as_str(), &assignment.right);
            self.replacements
                .push((id.name.as_str(), &assignment.right));
        } else if let Some(member) = assignment.left.as_member_expression() {
            self.record_write(
                member.object(),
                member.static_property_name().and_then(|key| key.as_str()),
                member.span().start,
            );
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        crate::property_writes::written_keys(call, |key| {
            if let Some(target) = call
                .arguments
                .first()
                .and_then(|arg| arg.as_expression())
                .map(Expression::get_inner_expression)
            {
                self.record_write(target, key, call.span.start);
            }
        });
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(value) = &ret.argument {
            self.return_evidence(value);
        }
    }
}

pub(super) fn object_assign(call: &CallExpression<'_>) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == "assign" && matches!(member.object.get_inner_expression(), Expression::Identifier(id) if id.name == "Object"))
}
