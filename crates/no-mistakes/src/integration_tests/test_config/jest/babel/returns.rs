//! Read all possible results without executing Babel's caller or environment API.
mod mutations;
use super::super::ast::exported_expression;
use super::Value;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::{shared, shared_project_arrays};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, ExportDefaultDeclarationKind, Expression, Function,
    ObjectExpression, Program, ReturnStatement, Statement,
};
use oxc_ast::ast::{BindingIdentifier, BlockStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::BTreeMap;

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

#[derive(Default)]
struct Returns<'a> {
    values: Vec<&'a Expression<'a>>,
    shadowed: std::collections::BTreeSet<String>,
    in_block: bool,
}

impl<'a> Visit<'a> for Returns<'a> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        if let Some(value) = &self.alloc(statement).argument {
            self.values.push(value);
        }
    }
    // A nested declaration can hide a binding from the flat lookup table.
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let previous = self.in_block;
        self.in_block = true;
        walk::walk_block_statement(self, block);
        self.in_block = previous;
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if self.in_block {
            self.shadowed.insert(id.name.to_string());
        }
    }

    // Nested callbacks do not return the exported options.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

pub(super) fn objects<'a>(
    program: &'a Program<'a>,
    bindings: &mut Bindings<'a>,
) -> Vec<Option<&'a ObjectExpression<'a>>> {
    let mut returns = Returns::default();
    returns.visit_program(program);
    bindings.retain(|name, _| !returns.shadowed.contains(name));
    let exported = exported_expression(program)
        .map(|expr| unwrap_ts_wrappers(shared::expression_value(expr, bindings)));
    let body = match exported {
        Some(Expression::ArrowFunctionExpression(arrow)) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Some(body.as_ref()),
            expr => {
                returns.values.extend(expr.as_expression());
                None
            }
        },
        Some(Expression::FunctionExpression(function)) => function.body.as_deref(),
        Some(Expression::Identifier(id)) => {
            shared_project_arrays::top_level_function_bodies(program)
                .get(id.name.as_str())
                .copied()
        }
        None => program.body.iter().find_map(|statement| {
            let Statement::ExportDefaultDeclaration(export) = statement else {
                return None;
            };
            let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &export.declaration else {
                return None;
            };
            f.body.as_deref()
        }),
        Some(Expression::ConditionalExpression(_)) => {
            returns.values.extend(exported);
            None
        }
        _ => {
            let Some(object) = shared::default_export_object(program, bindings) else {
                return Vec::new();
            };
            let mut objects = vec![Some(object)];
            if mutations::affects(program, bindings, exported_expression(program).as_slice()) {
                objects.push(None);
            }
            return objects;
        }
    };
    if let Some(body) = body {
        bindings.extend(shared::function_body_bindings(body));
        returns.visit_function_body(body);
        bindings.retain(|name, _| !returns.shadowed.contains(name));
    }
    let mut objects = Vec::new();
    if mutations::affects(program, bindings, &returns.values) {
        objects.push(None);
    }
    let mut seen = std::collections::BTreeSet::new();
    while let Some(expr) = returns.values.pop() {
        match unwrap_ts_wrappers(shared::expression_value(expr, bindings)) {
            Expression::ObjectExpression(object) => objects.push(Some(object.as_ref())),
            Expression::ConditionalExpression(branch) => {
                if seen.insert(branch.span.start) {
                    returns
                        .values
                        .extend([&branch.consequent, &branch.alternate]);
                }
            }
            _ => objects.push(None),
        }
    }
    objects
}

// Keep a restriction only when all possible returns agree on it.
pub(super) fn relative_roots(defaults: &[Value], configured: bool) -> &Value {
    if !configured {
        return &Value::Null;
    }
    let Some(first) = defaults.first() else {
        return &Value::Bool(true);
    };
    let roots = &first["babelrcRoots"];
    if defaults
        .iter()
        .all(|v| v.is_object() && v["babelrcRoots"] == *roots)
    {
        roots
    } else {
        &Value::Bool(true)
    }
}
