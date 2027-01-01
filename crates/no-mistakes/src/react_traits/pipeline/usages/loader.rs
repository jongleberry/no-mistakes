//! A loader has one proven result, or a set of possible sources for a gap.
use crate::react_traits::analyze::same_file::loaded_result;
mod picks;
use oxc_ast::{
    ast::{Expression, FunctionBody, Statement},
    AstKind,
};
use oxc_semantic::Semantic;
use picks::{field, local, selected};

type Target = (String, String);

pub(super) struct Selection<'a, 'b> {
    pub target: Option<Target>,
    pub uncertain: Option<&'b Expression<'a>>,
}

pub(super) fn select<'a, 'b>(
    input: &'b Expression<'a>,
    dynamic: bool,
    semantic: &'b Semantic<'a>,
    reference: impl Fn(&Expression<'_>) -> Option<Target>,
) -> Selection<'a, 'b> {
    let loader = input.get_inner_expression();
    let loader = if dynamic {
        field(loader, "loader").unwrap_or(loader)
    } else {
        loader
    };
    let mut selection = Selection {
        target: None,
        uncertain: Some(loader),
    };
    let mut function = loader;
    let mut block = None;
    if let Expression::Identifier(id) = loader {
        let scope = semantic.scoping();
        let Some(symbol) = scope.get_reference(id.reference_id()).symbol_id() else {
            return selection;
        };
        if semantic.symbol_references(symbol).any(|r| r.is_write()) {
            return selection;
        }
        match semantic.symbol_declaration(symbol).kind() {
            AstKind::VariableDeclarator(var) if var.id.get_binding_identifier().is_some() => {
                let Some(init) = &var.init else {
                    return selection;
                };
                function = init.get_inner_expression();
            }
            AstKind::Function(f) => block = f.body.as_deref(),
            _ => return selection,
        }
    }
    let result = match function {
        Expression::ArrowFunctionExpression(f) => {
            block = f.get_function_body();
            f.get_expression()
        }
        Expression::FunctionExpression(f) => {
            block = f.body.as_deref();
            None
        }
        _ => None,
    };
    let Some(body) = result.or_else(|| single_return(block?)) else {
        selection.target = block.and_then(local);
        if selection.target.is_some() {
            selection.uncertain = None;
        }
        return selection;
    };
    let (body, fallback) = success(body.get_inner_expression());
    selection.target = loaded_result(body).or_else(|| selected(body)).or_else(|| {
        let Expression::CallExpression(call) = body else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let Expression::Identifier(id) = &member.object else {
            return None;
        };
        let scope = semantic.scoping();
        if id.name != "Promise"
            || member.property.name != "resolve"
            || scope.get_reference(id.reference_id()).symbol_id().is_some()
        {
            return None;
        }
        reference(
            call.arguments
                .first()?
                .as_expression()?
                .get_inner_expression(),
        )
    });
    if selection.target.is_some() {
        selection.uncertain = fallback;
    }
    selection
}

fn single_return<'a, 'b>(block: &'b FunctionBody<'a>) -> Option<&'b Expression<'a>> {
    let [Statement::ReturnStatement(ret)] = block.statements.as_slice() else {
        return None;
    };
    ret.argument.as_ref()
}

fn success<'a, 'b>(body: &'b Expression<'a>) -> (&'b Expression<'a>, Option<&'b Expression<'a>>) {
    if let Expression::CallExpression(call) = body {
        if let Expression::StaticMemberExpression(member) = &call.callee {
            if member.property.name == "catch" {
                return (
                    member.object.get_inner_expression(),
                    call.arguments.first().and_then(|a| a.as_expression()),
                );
            }
        }
    }
    (body, None)
}
