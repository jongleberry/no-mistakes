use super::syntax::Syntax;
use super::{FileFacts, Function};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Declaration,
    ExportDefaultDeclarationKind, Expression, Program, Statement, VariableDeclaration,
};
use std::sync::Arc;

mod captures;
mod hidden;
pub(super) mod nested;
mod params;
use hidden::reject_hidden_code;
use params::params;

const UNSUPPORTED: &str = "the helper has a statement the check cannot follow";

type Lowered = Result<Function, &'static str>;

/// Lowers the top-level functions of a file, so a test that passes a fixture to
/// one of them can be followed.
pub(super) fn collect<'ast>(
    syntax: &Syntax<'_, 'ast>,
    program: &'ast Program<'ast>,
    facts: &mut FileFacts,
) {
    let scope = syntax.semantic.scoping();
    for symbol in scope.symbol_ids() {
        let top_level = scope.symbol_scope_id(symbol) == scope.root_scope_id();
        let name = scope.symbol_name(symbol).into();
        facts.names.insert(symbol, (name, top_level));
    }
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => declared(syntax, function, facts),
            Statement::VariableDeclaration(declaration) => bound(syntax, declaration, facts),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => declared(syntax, function, facts),
                Declaration::VariableDeclaration(declaration) => bound(syntax, declaration, facts),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                let lowered = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        if function.id.is_some() {
                            declared(syntax, function, facts);
                            continue;
                        }
                        lower_function(syntax, function)
                    }
                    declaration => declaration
                        .as_expression()
                        .and_then(|expression| lower_expression(syntax, expression)),
                };
                if let Some(lowered) = lowered {
                    // An anonymous default export is bound as `default`.
                    facts.functions.insert("default".into(), lowered);
                }
            }
            _ => {}
        }
    }
}

fn declared<'ast>(
    syntax: &Syntax<'_, 'ast>,
    function: &oxc_ast::ast::Function<'ast>,
    facts: &mut FileFacts,
) {
    let Some(id) = &function.id else { return };
    let mutated = id
        .symbol_id
        .get()
        .is_some_and(|symbol| syntax.semantic.scoping().symbol_is_mutated(symbol));
    if let Some(lowered) = lower_function(syntax, function).filter(|_| !mutated) {
        facts.functions.insert(id.name.as_str().into(), lowered);
    }
}

fn bound<'ast>(
    syntax: &Syntax<'_, 'ast>,
    declaration: &VariableDeclaration<'ast>,
    facts: &mut FileFacts,
) {
    if !(declaration.kind.is_const()
        || declaration.kind == oxc_ast::ast::VariableDeclarationKind::Let)
    {
        return;
    }
    for item in &declaration.declarations {
        let BindingPattern::BindingIdentifier(id) = &item.id else {
            continue;
        };
        if id
            .symbol_id
            .get()
            .is_some_and(|symbol| syntax.semantic.scoping().symbol_is_mutated(symbol))
        {
            continue;
        }
        if let Some(lowered) = item
            .init
            .as_ref()
            .and_then(|init| lower_expression(syntax, init))
        {
            facts.functions.insert(id.name.as_str().into(), lowered);
        }
    }
}

pub(super) fn lower_callback<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expression: &Expression<'ast>,
) -> Option<Arc<Function>> {
    lower_expression(syntax, expression)
        .and_then(Result::ok)
        .map(Arc::new)
}

fn lower_expression<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expression: &Expression<'ast>,
) -> Option<Lowered> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(lower_arrow(syntax, arrow)),
        Expression::FunctionExpression(function) => lower_function(syntax, function),
        _ => None,
    }
}

fn lower_arrow<'ast>(syntax: &Syntax<'_, 'ast>, arrow: &ArrowFunctionExpression<'ast>) -> Lowered {
    let (params, rest) = params(syntax, &arrow.params)?;
    let body = match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            reject_hidden_code(syntax, &body.statements)?;
            syntax
                .statements(&body.statements)
                .map_err(|_| UNSUPPORTED)?
        }
        body => {
            let expression = body.as_expression().ok_or(UNSUPPORTED)?;
            syntax.concise_body(expression).map_err(|_| UNSUPPORTED)?
        }
    };
    let same_function_params =
        captures::same_function_params(syntax.semantic, arrow.node_id(), &params, rest);
    Ok(Function {
        same_function_params,
        params,
        rest,
        body,
    })
}

/// `None` for a signature without a body, such as a TypeScript overload.
fn lower_function<'ast>(
    syntax: &Syntax<'_, 'ast>,
    function: &oxc_ast::ast::Function<'ast>,
) -> Option<Lowered> {
    let body = function.body.as_ref()?;
    Some((|| {
        if function.generator {
            return Err("the helper is a generator");
        }
        let (params, rest) = params(syntax, &function.params)?;
        reject_hidden_code(syntax, &body.statements)?;
        let same_function_params =
            captures::same_function_params(syntax.semantic, function.node_id(), &params, rest);
        Ok(Function {
            same_function_params,
            params,
            rest,
            body: syntax
                .statements(&body.statements)
                .map_err(|_| UNSUPPORTED)?,
        })
    })())
}
