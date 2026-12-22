//! Swift (PostgresNIO) held-client extractor using tree-sitter-swift.
use super::model::{BindingKind, FuncIr, ModuleIr, StmtIr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod control;
mod exprs;
mod stmts;
mod types;

pub(super) struct SwiftCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) imports: BTreeSet<String>,
    pub(super) var_types: BTreeMap<String, String>,
    pub(super) stored_props: BTreeSet<String>,
}

impl<'a> SwiftCtx<'a> {
    pub(super) fn text(&self, node: Node<'a>) -> &'a str {
        node.utf8_text(self.src).unwrap_or("")
    }

    pub(super) fn has_driver_import(&self) -> bool {
        self.imports.contains("PostgresNIO")
    }

    pub(super) fn classify_type(&self, ty: &str) -> BindingKind {
        types::classify_type(ty, self)
    }

    pub(super) fn is_pool_type(&self, ty: &str) -> bool {
        types::is_pool_type(ty, self)
    }

    pub(super) fn external_modules(&self, recv: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(ty) = self.var_types.get(recv) {
            if !self.is_pool_type(ty) {
                out.push(ty.clone());
                if let Some((m, _)) = ty.split_once('.') {
                    out.push(m.to_owned());
                }
            }
        } else if self.imports.contains(recv) {
            out.push(recv.to_owned());
        }
        out
    }
}

pub(super) fn extract(source: &str) -> Result<ModuleIr, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .map_err(|e| format!("Could not initialize Swift parser: {e}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "Could not parse Swift source".to_owned())?;
    if tree.root_node().has_error() {
        return Err("Could not parse Swift source".to_owned());
    }
    let mut imports = BTreeSet::new();
    let mut fn_nodes = Vec::new();
    let mut top_props = Vec::new();
    let mut top_stmts = Vec::new();
    control::walk_swift(
        tree.root_node(),
        source.as_bytes(),
        &[],
        &mut imports,
        &mut top_props,
        &mut top_stmts,
        &mut fn_nodes,
    );
    fn_nodes.sort_by_key(|(n, _)| n.start_byte());
    let mut init_ctx = SwiftCtx {
        src: source.as_bytes(),
        imports: imports.clone(),
        var_types: BTreeMap::new(),
        stored_props: BTreeSet::new(),
    };
    let mut init = Vec::new();
    for prop in top_props {
        stmts::extract_property(prop, &mut init_ctx, &mut init);
    }
    let mut funcs = Vec::new();
    if !top_stmts.is_empty() {
        let mut body = Vec::new();
        for stmt in top_stmts {
            stmts::extract_stmt_pub(stmt, &mut init_ctx, &mut body);
        }
        if !body.is_empty() {
            funcs.push(FuncIr {
                name: "<top-level>".to_owned(),
                pool_params: Vec::new(),
                shadowed_params: Vec::new(),
                body,
            });
        }
    }
    for (node, props) in fn_nodes {
        let mut ctx = SwiftCtx {
            src: source.as_bytes(),
            imports: imports.clone(),
            var_types: BTreeMap::new(),
            stored_props: BTreeSet::new(),
        };
        if let Some(func) = extract_func(node, &props, &mut ctx) {
            funcs.push(func);
        }
    }
    Ok(ModuleIr { init, funcs })
}

fn extract_func(
    node: Node<'_>,
    props: &control::SwiftProps,
    ctx: &mut SwiftCtx<'_>,
) -> Option<FuncIr> {
    let name = match node.kind() {
        "init_declaration" => format!("<init:{}>", node.start_position().row + 1),
        "deinit_declaration" => format!("<deinit:{}>", node.start_position().row + 1),
        _ => ctx
            .text(
                node.child_by_field_name("name")
                    .or_else(|| find_child(node, "simple_identifier"))?,
            )
            .to_owned(),
    };
    let body_node = node
        .child_by_field_name("body")
        .or_else(|| find_child(node, "function_body"))?;
    let mut pool_params = Vec::new();
    let mut param_names = BTreeSet::new();
    let mut body = Vec::new();
    let mut idx = 0usize;
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() != "parameter" {
            continue;
        }
        let pname = child
            .child_by_field_name("name")
            .or_else(|| find_child(child, "simple_identifier"))
            .map(|n| ctx.text(n).to_owned());
        let ty = child
            .child_by_field_name("type")
            .or_else(|| find_child(child, "user_type"))
            .map(|t| ctx.text(t).to_owned());
        if let (Some(pname), Some(ty)) = (pname, ty) {
            param_names.insert(pname.clone());
            match ctx.classify_type(&ty) {
                BindingKind::Pool => pool_params.push((pname.clone(), Some(idx))),
                BindingKind::NonPool => body.push(StmtIr::NonPool {
                    binding: pname.clone(),
                }),
                BindingKind::Unknown => {}
            }
            ctx.var_types.insert(pname, ty);
        }
        idx += 1;
    }
    control::seed_stored_props(props, &param_names, ctx, &mut body);
    body.extend(stmts::extract_stmts(body_node, ctx));
    Some(FuncIr {
        name,
        pool_params,
        shadowed_params: param_names.into_iter().collect(),
        body,
    })
}

pub(super) fn find_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cur = node.walk();
    let found = node.named_children(&mut cur).find(|c| c.kind() == kind);
    found
}

pub(super) fn find_descendant<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut stack = vec![node];
    while let Some(cur_node) = stack.pop() {
        if cur_node.kind() == kind {
            return Some(cur_node);
        }
        let base = stack.len();
        let mut cur = cur_node.walk();
        stack.extend(cur_node.named_children(&mut cur));
        stack[base..].reverse();
    }
    None
}
