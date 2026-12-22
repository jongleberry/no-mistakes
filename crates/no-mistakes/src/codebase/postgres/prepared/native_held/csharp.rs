//! C# (NpgsqlDataSource) held-client extractor using tree-sitter-c-sharp.
use super::model::{FuncIr, ModuleIr, StmtIr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod control;
mod exprs;
mod helpers;
mod stmts;
mod using_stmt;

pub(super) struct CsCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) usings: BTreeSet<String>,
    pub(super) var_types: BTreeMap<String, String>,
    pub(super) field_names: BTreeSet<String>,
}

impl<'a> CsCtx<'a> {
    pub(super) fn text(&self, node: Node<'a>) -> &'a str {
        node.utf8_text(self.src).unwrap_or("")
    }

    pub(super) fn is_pool_type(&self, ty: &str) -> bool {
        let base = ty.trim().trim_end_matches('?');
        base == "Npgsql.NpgsqlDataSource"
            || (self.usings.contains("Npgsql")
                && matches!(base, "NpgsqlDataSource" | "DbDataSource"))
            || (self.usings.contains("System.Data.Common") && base == "DbDataSource")
    }

    pub(super) fn is_pool_builder(&self, recv: &str) -> bool {
        recv == "Npgsql.NpgsqlDataSourceBuilder"
            || (recv == "NpgsqlDataSourceBuilder" && self.usings.contains("Npgsql"))
            || self.var_types.get(recv).is_some_and(|t| {
                t == "Npgsql.NpgsqlDataSourceBuilder"
                    || (self.usings.contains("Npgsql") && t == "NpgsqlDataSourceBuilder")
            })
    }

    pub(super) fn external_modules(&self, recv: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(ty) = self.var_types.get(recv) {
            if !self.is_pool_type(ty) {
                out.push(ty.clone());
                if let Some((ns, _)) = ty.split_once('.') {
                    out.push(ns.to_owned());
                }
            }
        } else if self.usings.contains(recv)
            || (recv.chars().next().is_some_and(char::is_uppercase)
                && !matches!(
                    recv,
                    "NpgsqlDataSource" | "NpgsqlConnection" | "Task" | "Console"
                ))
        {
            out.push(recv.to_owned());
        }
        out
    }
}

pub(super) fn extract(source: &str) -> Result<ModuleIr, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .map_err(|e| format!("Could not initialize C# parser: {e}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "Could not parse C# source".to_owned())?;
    if tree.root_node().has_error() {
        return Err("Could not parse C# source".to_owned());
    }
    if helpers::has_top_level_statement(tree.root_node()) {
        return Err("Top-level C# statements are not analyzed".to_owned());
    }
    let mut usings = BTreeSet::new();
    let mut funcs = Vec::new();
    collect_top(tree.root_node(), source.as_bytes(), &mut usings, &mut funcs);
    Ok(ModuleIr {
        init: Vec::new(),
        funcs,
    })
}

fn collect_top(root: Node<'_>, src: &[u8], usings: &mut BTreeSet<String>, funcs: &mut Vec<FuncIr>) {
    let mut methods: Vec<(Node<'_>, Vec<(String, String)>)> = Vec::new();
    walk_top(root, src, &[], usings, &mut methods);
    methods.sort_by_key(|(n, _)| n.start_byte());
    for (method, fields) in methods {
        let mut ctx = CsCtx {
            src,
            usings: usings.clone(),
            var_types: BTreeMap::new(),
            field_names: BTreeSet::new(),
        };
        if let Some(func) = extract_method(method, &fields, &mut ctx) {
            funcs.push(func);
        }
    }
}

fn walk_top<'a>(
    node: Node<'a>,
    src: &[u8],
    fields: &[(String, String)],
    usings: &mut BTreeSet<String>,
    methods: &mut Vec<(Node<'a>, Vec<(String, String)>)>,
) {
    match node.kind() {
        "using_directive" => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                if matches!(child.kind(), "identifier" | "qualified_name") {
                    let name = child.utf8_text(src).unwrap_or("");
                    usings.insert(name.to_owned());
                    if let Some(last) = name.rsplit('.').next() {
                        usings.insert(last.to_owned());
                    }
                }
            }
        }
        "class_declaration" | "struct_declaration" | "record_declaration" => {
            let mut next_fields = fields.to_vec();
            next_fields.extend(control::collect_type_fields(node, src));
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                walk_top(child, src, &next_fields, usings, methods);
            }
        }
        "method_declaration" => methods.push((node, fields.to_vec())),
        _ => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                walk_top(child, src, fields, usings, methods);
            }
        }
    }
}

fn extract_method(
    node: Node<'_>,
    fields: &[(String, String)],
    ctx: &mut CsCtx<'_>,
) -> Option<FuncIr> {
    let name = ctx.text(node.child_by_field_name("name")?).to_owned();
    let params = node.child_by_field_name("parameters")?;
    let body_node = node
        .child_by_field_name("body")
        .or_else(|| find_child(node, "arrow_expression_clause"))?;
    let mut pool_params = Vec::new();
    let mut param_names = BTreeSet::new();
    let mut body = Vec::new();
    let mut cur = params.walk();
    for (idx, param) in params
        .named_children(&mut cur)
        .filter(|n| n.kind() == "parameter")
        .enumerate()
    {
        let Some(pname) = param
            .child_by_field_name("name")
            .map(|n| ctx.text(n).to_owned())
        else {
            continue;
        };
        param_names.insert(pname.clone());
        if let Some(ty) = param
            .child_by_field_name("type")
            .map(|t| ctx.text(t).to_owned())
        {
            if ctx.is_pool_type(&ty) {
                pool_params.push((pname.clone(), Some(idx)));
            } else {
                body.push(StmtIr::NonPool {
                    binding: pname.clone(),
                });
            }
            ctx.var_types.insert(pname, ty);
        }
    }
    control::seed_type_fields(fields, &param_names, ctx, &mut body);
    if body_node.kind() == "arrow_expression_clause" {
        if let Some(expr) = body_node.named_child(0) {
            exprs::extract_expr(expr, None, false, None, ctx, &mut body);
        }
        body.push(StmtIr::Return);
    } else {
        body.extend(stmts::extract_block(body_node, ctx));
    }
    Some(FuncIr {
        name,
        pool_params,
        shadowed_params: Vec::new(),
        body,
    })
}

use helpers::find_child;
