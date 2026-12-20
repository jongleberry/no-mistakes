use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Statement, VariableDeclaration};
use oxc_syntax::operator::UnaryOperator;

pub(super) struct LexicalBinding<'a> {
    pub(super) name: &'a str,
    pub(super) initialized_at: u32,
}

pub(super) fn lexical_declaration_names<'a>(
    decl: &'a VariableDeclaration<'a>,
) -> impl Iterator<Item = (&'a str, u32)> + 'a {
    let lexical = !decl.kind.is_var();
    decl.declarations
        .iter()
        .filter(move |_| lexical)
        .flat_map(|item| {
            item.id
                .get_binding_identifiers()
                .into_iter()
                .map(move |id| (id.name.as_str(), item.span.end))
        })
}

pub(super) fn lexical_names<'a>(
    decl: &'a VariableDeclaration<'a>,
) -> impl Iterator<Item = &'a str> + 'a {
    lexical_declaration_names(decl).map(|(name, _)| name)
}

pub(super) fn statement_locals<'a>(statements: &'a [Statement<'a>]) -> Vec<&'a str> {
    let mut locals = Vec::new();
    for stmt in statements {
        match stmt {
            Statement::VariableDeclaration(decl) => locals.extend(lexical_names(decl)),
            Statement::ClassDeclaration(class) => {
                locals.extend(class.id.iter().map(|id| id.name.as_str()));
            }
            Statement::FunctionDeclaration(func) => {
                locals.extend(func.id.iter().map(|id| id.name.as_str()));
            }
            _ => {}
        }
    }
    locals
}

pub(super) fn lexical_bindings<'a>(statements: &'a [Statement<'a>]) -> Vec<LexicalBinding<'a>> {
    let mut bindings = Vec::new();
    for stmt in statements {
        match stmt {
            Statement::VariableDeclaration(decl) => {
                bindings.extend(
                    lexical_declaration_names(decl).map(|(name, initialized_at)| LexicalBinding {
                        name,
                        initialized_at,
                    }),
                );
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    bindings.push(LexicalBinding {
                        name: id.name.as_str(),
                        initialized_at: class.span.end,
                    });
                }
            }
            _ => {}
        }
    }
    bindings
}

pub(super) fn unwrap_logical_not_chain<'a>(expr: &'a Expression<'a>) -> &'a Expression<'a> {
    let mut expr = unwrap_ts_wrappers(expr);
    while let Expression::UnaryExpression(unary) = expr {
        if unary.operator != UnaryOperator::LogicalNot {
            break;
        }
        expr = unwrap_ts_wrappers(&unary.argument);
    }
    expr
}
