use super::super::{helpers::method_name, ServerRouteVisitor};
use super::path::{tanstack_method, NormalizedTanstackPath, TANSTACK_SOURCES};
use crate::server_routes_extract::model::{Framework, RouteSite};
use crate::text::line_number;
use no_mistakes_ts_facts::ast::member_property_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Declaration, Expression, Program, PropertyKey, Statement};
use std::collections::{HashMap, HashSet};

pub(super) const TANSTACK_BINDING: &str = "TanStackStart";

pub(super) fn put_tanstack_handler(
    path: &std::path::Path,
    source: &str,
    key: &PropertyKey<'_>,
    offset: u32,
    normalized: &NormalizedTanstackPath,
    query_params: Vec<String>,
    consts: &HashMap<&str, &Expression<'_>>,
    sites: &mut Vec<RouteSite>,
) -> Option<u32> {
    let Some(name) = super::support::static_key_name(key, consts) else {
        return Some(offset);
    };
    let Some(verb) = tanstack_method(&name) else {
        return None;
    };
    let method = method_name(verb);
    let site = RouteSite {
        file: path.to_path_buf(),
        line: line_number(source, offset),
        binding: TANSTACK_BINDING.to_string(),
        method: method.clone(),
        raw_path: normalized.reported.clone(),
        path: normalized.matching.clone(),
        query_params,
        framework: Framework::TanstackStart,
        implicit_head: false,
    };
    if let Some(existing) = sites.iter_mut().find(|prev| prev.method == method) {
        *existing = site;
    } else {
        sites.push(site);
    }
    None
}

pub(super) fn top_level_exprs<'a>(program: &'a Program<'a>) -> Vec<&'a Expression<'a>> {
    let mut exprs = Vec::new();
    for stmt in &program.body {
        match stmt {
            Statement::VariableDeclaration(decl) => {
                exprs.extend(
                    decl.declarations
                        .iter()
                        .filter_map(|item| item.init.as_ref()),
                );
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    exprs.extend(
                        decl.declarations
                            .iter()
                            .filter_map(|item| item.init.as_ref()),
                    );
                }
            }
            Statement::ExpressionStatement(expr) => exprs.push(&expr.expression),
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(expr) = export.declaration.as_expression() {
                    exprs.push(expr);
                }
            }
            _ => {}
        }
    }
    exprs
}

pub(super) struct TanstackImports {
    file_fns: HashSet<String>,
    server_fns: HashSet<String>,
    namespaces: HashSet<String>,
}

impl TanstackImports {
    pub(super) fn from_visitor(visitor: &ServerRouteVisitor<'_>) -> Self {
        let (mut file_fns, mut server_fns, mut namespaces) =
            (HashSet::new(), HashSet::new(), HashSet::new());
        for import in &visitor.facts.imports {
            if !TANSTACK_SOURCES.contains(&import.source.as_str()) {
                continue;
            }
            match import.imported.as_str() {
                "createFileRoute" => {
                    file_fns.insert(import.local.clone());
                }
                "createServerFileRoute" => {
                    server_fns.insert(import.local.clone());
                }
                "*" => {
                    namespaces.insert(import.local.clone());
                }
                _ => {}
            }
        }
        Self {
            file_fns,
            server_fns,
            namespaces,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.file_fns.is_empty() && self.server_fns.is_empty() && self.namespaces.is_empty()
    }

    pub(super) fn factory_arg<'a>(
        &self,
        call: &'a CallExpression<'a>,
        server: bool,
    ) -> Option<&'a Expression<'a>> {
        let (fns, name) = if server {
            (&self.server_fns, "createServerFileRoute")
        } else {
            (&self.file_fns, "createFileRoute")
        };
        let matched = match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) => fns.contains(id.name.as_str()),
            expr => expr.as_member_expression().is_some_and(|m| {
                matches!(
                    unwrap_ts_wrappers(m.object()),
                    Expression::Identifier(id) if self.namespaces.contains(id.name.as_str())
                ) && member_property_name(m).as_deref() == Some(name)
            }),
        };
        matched
            .then(|| call.arguments.first().and_then(|a| a.as_expression()))
            .flatten()
    }

    pub(super) fn server_route_arg<'a>(
        &self,
        expr: &'a Expression<'a>,
    ) -> Option<&'a Expression<'a>> {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        self.factory_arg(call, true).or_else(|| {
            call.callee
                .as_member_expression()
                .and_then(|m| self.server_route_arg(m.object()))
        })
    }
}
