use super::{
    export_expression, BTreeMap, BTreeSet, Expression, ObjectExpression, Program, Statement,
};
use oxc_ast::ast::{ArrowFunctionBody, ExportDefaultDeclarationKind, FunctionBody};

use oxc_ast::ast::{Function, ReturnStatement, VariableDeclarationKind};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

#[derive(Default)]
struct Evidence {
    locals: BTreeMap<String, u32>,
    location: Option<u32>,
}

impl Evidence {
    fn result(&self, value: &Expression<'_>) -> Option<u32> {
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            match value.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    if !matches!(
                        super::lookup(object, &BTreeMap::new(), "basePath"),
                        super::Property::Absent
                    ) {
                        return Some(object.span.start);
                    }
                }
                Expression::Identifier(id) => {
                    if let Some(start) = self.locals.get(id.name.as_str()) {
                        return Some(*start);
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    pending.extend([&choice.consequent, &choice.alternate]);
                }
                Expression::LogicalExpression(choice) => {
                    pending.extend([&choice.left, &choice.right]);
                }
                Expression::CallExpression(call) => {
                    pending.extend(call.arguments.first().and_then(|arg| arg.as_expression()));
                }
                _ => {}
            }
        }
        None
    }
}

impl<'a> Visit<'a> for Evidence {
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_semantic::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let (Some(name), Some(value)) = (super::binding_identifier_name(&decl.id), &decl.init) {
            if let Some(start) = self.result(value) {
                self.locals.insert(name.to_owned(), start);
            }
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
                    self.locals.insert(id.name.to_string(), member.span().start);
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

fn returned<'a>(
    body: &'a FunctionBody<'a>,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => return ret.argument.as_ref(),
        [Statement::VariableDeclaration(decl), Statement::ReturnStatement(ret)]
            if decl.kind == VariableDeclarationKind::Const =>
        {
            if let ([binding], Some(Expression::Identifier(name))) = (
                decl.declarations.as_slice(),
                ret.argument.as_ref().map(Expression::get_inner_expression),
            ) {
                if super::binding_identifier_name(&binding.id) == Some(name.name.as_str()) {
                    return binding.init.as_ref();
                }
            }
        }
        _ => {}
    }
    // A complex factory alone is no evidence of a mount. Retain explicit
    // keys and opaque spreads when control flow prevents a single result.
    let mut visitor = Evidence::default();
    visitor.visit_function_body(body);
    *evidence = visitor.location;
    None
}

/// Follow the config argument through wrappers and simple local factories.
/// A function parameter can shadow an outer binding, so only use literal
/// properties when the returned object comes from a parameterized function.
pub fn mount_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    evidence: &mut Option<u32>,
) -> Option<(&'a ObjectExpression<'a>, bool)> {
    let declared = |name: Option<&str>, evidence: &mut Option<u32>| {
        program.body.iter().find_map(|statement| {
            let function = match statement {
                Statement::ExportDefaultDeclaration(export) if name.is_none() => {
                    let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                        &export.declaration
                    else {
                        return None;
                    };
                    function
                }
                Statement::FunctionDeclaration(function)
                    if name.is_some() && function.id.as_ref()?.name.as_str() == name? =>
                {
                    function
                }
                _ => return None,
            };
            Some((
                returned(function.body.as_deref()?, evidence)?,
                !function.params.items.is_empty(),
            ))
        })
    };
    let (mut value, mut shadowed) = export_expression(program)
        .map(|expr| (expr, false))
        .or_else(|| declared(None, evidence))?;
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        value = match inner {
            Expression::ObjectExpression(object) => return Some((object, shadowed)),
            Expression::Identifier(id) if !shadowed && seen.insert(id.name.as_str()) => {
                if let Some(binding) = bindings.get(id.name.as_str()) {
                    binding
                } else {
                    (value, shadowed) = declared(Some(id.name.as_str()), evidence)?;
                    continue;
                }
            }
            Expression::CallExpression(call) => match call.arguments.first() {
                Some(argument) => argument.as_expression()?,
                None => &call.callee,
            },
            Expression::ArrowFunctionExpression(arrow) => {
                shadowed |= !arrow.params.items.is_empty();
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => returned(body, evidence)?,
                    body => body.as_expression()?,
                }
            }
            Expression::FunctionExpression(function) => {
                shadowed |= !function.params.items.is_empty();
                returned(function.body.as_deref()?, evidence)?
            }
            _ => {
                *evidence = Evidence::default().result(inner);
                return None;
            }
        };
    }
}
