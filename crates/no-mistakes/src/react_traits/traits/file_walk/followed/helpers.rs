use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, Expression, Program, Statement,
    VariableDeclaration,
};
use oxc_span::Span;
use std::collections::HashMap;

pub(super) fn declarations(program: &Program<'_>) -> HashMap<String, Span> {
    let mut helpers = HashMap::new();
    let mut add = |id: &BindingIdentifier<'_>, span: Span| {
        helpers.insert(id.name.to_string(), span);
    };
    for stmt in &program.body {
        match stmt {
            Statement::FunctionDeclaration(f) if !f.generator => {
                if let Some(id) = &f.id {
                    add(id, f.span);
                }
            }
            Statement::VariableDeclaration(v) => variables(v, &mut add),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::FunctionDeclaration(f) if !f.generator => {
                    if let Some(id) = &f.id {
                        add(id, f.span);
                    }
                }
                Declaration::VariableDeclaration(v) => variables(v, &mut add),
                _ => {}
            },
            _ => {}
        }
    }
    helpers
}

fn variables(v: &VariableDeclaration<'_>, add: &mut impl FnMut(&BindingIdentifier<'_>, Span)) {
    for decl in &v.declarations {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            match init.get_inner_expression() {
                Expression::ArrowFunctionExpression(_) => add(id, decl.span),
                Expression::FunctionExpression(f) if !f.generator => add(id, decl.span),
                _ => {}
            }
        }
    }
}
