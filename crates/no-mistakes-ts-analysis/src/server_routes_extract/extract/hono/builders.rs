use super::super::helpers::const_string;
use crate::server_routes_extract::model::HonoExport;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Declaration, Expression, Function, FunctionBody,
    Statement, VariableDeclarationKind,
};
use std::collections::HashMap;

// A dynamic template still identifies a path builder, even without a concrete path.
pub(in crate::server_routes_extract::extract) type Constants = HashMap<String, Option<String>>;

pub(in crate::server_routes_extract::extract) fn lookup(
    constants: Option<&Constants>,
) -> impl Fn(&str) -> HonoExport + '_ {
    move |name| {
        constants
            .and_then(|values| values.get(name))
            .cloned()
            .map_or(HonoExport::Handler, HonoExport::PathBuilder)
    }
}

fn declaration<'a>(statement: &'a Statement<'a>) -> Option<&'a Declaration<'a>> {
    match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => statement.as_declaration(),
    }
}

pub(in crate::server_routes_extract::extract) fn hoisted<'a>(
    statement: &'a Statement<'a>,
) -> Option<&'a Function<'a>> {
    if let Statement::ExportDefaultDeclaration(export) = statement {
        if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(function) =
            &export.declaration
        {
            return Some(function);
        }
    }
    match declaration(statement)? {
        Declaration::FunctionDeclaration(function) => Some(function),
        _ => None,
    }
}

// Only immutable module literals can be read independently of call order.
pub(in crate::server_routes_extract::extract) fn collect_constants(
    statements: &[Statement<'_>],
) -> Constants {
    let mut constants = HashMap::new();
    for statement in statements {
        let Some(Declaration::VariableDeclaration(vars)) = declaration(statement) else {
            continue;
        };
        if vars.kind != VariableDeclarationKind::Const {
            continue;
        }
        for var in &vars.declarations {
            if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &var.id {
                if let Some(
                    value @ (Expression::StringLiteral(_) | Expression::TemplateLiteral(_)),
                ) = var.init.as_ref().map(Expression::get_inner_expression)
                {
                    constants.insert(id.name.to_string(), const_string(value));
                }
            }
        }
    }
    constants
}

pub(in crate::server_routes_extract::extract) enum Callable {
    Direct(HonoExport),
    Factory(HonoExport),
}

impl Callable {
    pub(in crate::server_routes_extract::extract) fn function(
        function: &Function<'_>,
        lookup: &dyn Fn(&str) -> HonoExport,
    ) -> Self {
        if function.r#async || function.generator {
            return Self::Direct(HonoExport::Handler);
        }
        let result = function.body.as_deref().and_then(single_return);
        // A named expression binds its own name inside any function it returns.
        Self::result(result, &|name| {
            if function.params.is_empty() && function.id.as_ref().is_none_or(|id| id.name != name) {
                lookup(name)
            } else {
                HonoExport::Handler
            }
        })
    }

    pub(in crate::server_routes_extract::extract) fn arrow(
        arrow: &ArrowFunctionExpression<'_>,
        lookup: &dyn Fn(&str) -> HonoExport,
    ) -> Self {
        if arrow.r#async {
            return Self::Direct(HonoExport::Handler);
        }
        let result = match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => single_return(body),
            body => Some(body.to_expression()),
        };
        Self::result(result, &|name| {
            if arrow.params.is_empty() {
                lookup(name)
            } else {
                HonoExport::Handler
            }
        })
    }

    fn result(expr: Option<&Expression<'_>>, lookup: &dyn Fn(&str) -> HonoExport) -> Self {
        match expr.map(Expression::get_inner_expression) {
            Some(value @ (Expression::StringLiteral(_) | Expression::TemplateLiteral(_))) => {
                Self::Direct(HonoExport::PathBuilder(const_string(value)))
            }
            Some(Expression::Identifier(id)) => Self::Direct(lookup(id.name.as_str())),
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                Self::Factory(Self::arrow(arrow, lookup).export())
            }
            Some(Expression::FunctionExpression(function)) => {
                Self::Factory(Self::function(function, lookup).export())
            }
            _ => Self::Direct(HonoExport::Handler),
        }
    }

    pub(in crate::server_routes_extract::extract) fn export(self) -> HonoExport {
        match self {
            Self::Direct(value) => value,
            Self::Factory(_) => HonoExport::Handler,
        }
    }
}

// Only a single unconditional return rules out middleware.
fn single_return<'a>(body: &'a FunctionBody<'_>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
        return None;
    };
    ret.argument.as_ref()
}

impl HonoExport {
    pub(in crate::server_routes_extract::extract) fn from_function(
        function: &Function<'_>,
    ) -> Self {
        Callable::function(function, &lookup(None)).export()
    }
}
