//! Project only the default export of framework configuration modules.
use oxc_ast::ast::{AssignmentTarget, Expression, Program, Statement};
use oxc_semantic::SemanticBuilderReturn;
use std::path::Path;
mod options;
mod routes;
mod vite;
mod vite_bindings;
mod vite_reach;
mod vite_require;
mod vite_walk;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub(crate) enum Directory {
    #[default]
    Default,
    Known(String),
    Unknown,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Config {
    pub remix_plugin: bool,
    pub route_config: bool,
    pub directory: Directory,
    pub files: Vec<String>,
    pub flat: Vec<Flat>,
    pub incomplete: bool,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Flat {
    pub root: Option<String>,
    pub ignored: Vec<String>,
    pub root_unknown: bool,
    pub ignored_unknown: bool,
}

pub(crate) fn collect(
    path: &Path,
    program: &Program<'_>,
    semantic: Option<&SemanticBuilderReturn<'_>>,
) -> Option<Box<Config>> {
    let stem = path.file_stem()?.to_str()?;
    let is_routes = match stem {
        "routes" => true,
        "react-router.config" | "remix.config" | "vite.config" => false,
        _ => return None,
    };
    let mut config = Config::default();
    if stem == "vite.config" {
        vite::remix(program, semantic, &mut config)?;
        return Some(Box::new(config));
    }
    let default = program.body.iter().find_map(|stmt| match stmt {
        Statement::ExportDefaultDeclaration(d) => d.declaration.as_expression(),
        Statement::ExpressionStatement(s) if !is_routes => {
            let Expression::AssignmentExpression(a) = &s.expression else {
                return None;
            };
            let AssignmentTarget::StaticMemberExpression(m) = &a.left else {
                return None;
            };
            (m.object.is_specific_id("module") && m.property.name == "exports").then_some(&a.right)
        }
        _ => None,
    });
    if !is_routes {
        if let Some(expr) = default {
            let mut flat = Flat::default();
            options::parse_config(expr.get_inner_expression(), &mut flat, &mut config);
            config.flat.push(flat);
        } else {
            config.directory = Directory::Unknown;
            config.incomplete = true;
        }
        return Some(Box::new(config));
    }
    match default {
        Some(expr) => routes::collect_routes(program, expr, &mut config),
        None => config.incomplete = true,
    }
    Some(Box::new(config))
}
