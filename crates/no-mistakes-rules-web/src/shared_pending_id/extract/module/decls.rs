//! Variable and function declaration helpers for `extract/module.rs`.

use super::super::super::facts::{Export, FilePendingFacts};
use super::{unwrap_wrapper, TopUnit};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    Expression, Function, VariableDeclaration,
};

pub(super) fn read_default<'a>(
    e: &'a ExportDefaultDeclaration<'a>,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
    match &e.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
            let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
            facts
                .exports
                .insert("default".into(), Export::Local(name.to_owned()));
            Some(TopUnit::Function {
                name: name.to_owned(),
                func: f,
            })
        }
        other => match unwrap_wrapper(other.as_expression()?) {
            Expression::Identifier(id) => {
                facts
                    .exports
                    .insert("default".into(), Export::Local(id.name.to_string()));
                None
            }
            Expression::ArrowFunctionExpression(arrow) => {
                facts
                    .exports
                    .insert("default".into(), Export::Local("default".into()));
                Some(TopUnit::Arrow {
                    name: "default".into(),
                    arrow,
                })
            }
            Expression::FunctionExpression(func) => {
                facts
                    .exports
                    .insert("default".into(), Export::Local("default".into()));
                Some(TopUnit::Function {
                    name: "default".into(),
                    func,
                })
            }
            _ => None,
        },
    }
}

pub(super) fn read_decl<'a>(
    decl: &'a Declaration<'a>,
    exported: bool,
    facts: &mut FilePendingFacts,
) -> Vec<TopUnit<'a>> {
    match decl {
        Declaration::FunctionDeclaration(f) => read_fn(f, exported, facts).into_iter().collect(),
        Declaration::VariableDeclaration(v) => read_var(v, exported, facts),
        _ => Vec::new(),
    }
}

pub(super) fn read_fn<'a>(
    func: &'a Function<'a>,
    exported: bool,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
    let name = func.id.as_ref()?.name.to_string();
    if exported {
        facts
            .exports
            .insert(name.clone(), Export::Local(name.clone()));
    }
    Some(TopUnit::Function { name, func })
}

pub(super) fn read_var<'a>(
    decl: &'a VariableDeclaration<'a>,
    exported: bool,
    facts: &mut FilePendingFacts,
) -> Vec<TopUnit<'a>> {
    decl.declarations
        .iter()
        .filter_map(|declarator| {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                return None;
            };
            let name = id.name.to_string();
            if exported {
                facts
                    .exports
                    .insert(name.clone(), Export::Local(name.clone()));
            }
            match unwrap_wrapper(declarator.init.as_ref()?) {
                Expression::ArrowFunctionExpression(arrow) => Some(TopUnit::Arrow { name, arrow }),
                Expression::FunctionExpression(func) => Some(TopUnit::Function { name, func }),
                Expression::Identifier(alias) => {
                    facts.aliases.insert(name, alias.name.to_string());
                    None
                }
                _ => None,
            }
        })
        .collect()
}
