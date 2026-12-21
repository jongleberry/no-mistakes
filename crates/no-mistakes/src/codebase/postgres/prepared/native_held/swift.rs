//! Swift (PostgresNIO) held-client extractor using tree-sitter-swift.
use super::model::{FuncIr, ModuleIr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod exprs;
mod stmts;

pub(super) struct SwiftCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) imports: BTreeSet<String>,
    pub(super) var_types: BTreeMap<String, String>,
}

impl<'a> SwiftCtx<'a> {
    pub(super) fn text(&self, node: Node<'a>) -> &'a str {
        node.utf8_text(self.src).unwrap_or("")
    }

    pub(super) fn is_pool_type(&self, ty: &str) -> bool {
        let base = ty.trim().trim_end_matches('?');
        matches!(
            base,
            "PostgresClient" | "PostgresNIO.PostgresClient" | "EventLoopGroupConnectionPool"
        ) || base.starts_with("EventLoopGroupConnectionPool<")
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
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "import_declaration" => {
                if let Some(id) = find_descendant(node, "identifier") {
                    imports.insert(id.utf8_text(source.as_bytes()).unwrap_or("").to_owned());
                }
            }
            "function_declaration" => fn_nodes.push(node),
            _ => {
                let mut cur = node.walk();
                for child in node.named_children(&mut cur) {
                    stack.push(child);
                }
            }
        }
    }
    fn_nodes.sort_by_key(|n| n.start_byte());
    let mut funcs = Vec::new();
    for node in fn_nodes {
        let mut ctx = SwiftCtx {
            src: source.as_bytes(),
            imports: imports.clone(),
            var_types: BTreeMap::new(),
        };
        if let Some(func) = extract_func(node, &mut ctx) {
            funcs.push(func);
        }
    }
    Ok(ModuleIr {
        init: Vec::new(),
        funcs,
    })
}

fn extract_func(node: Node<'_>, ctx: &mut SwiftCtx<'_>) -> Option<FuncIr> {
    let name = ctx
        .text(
            node.child_by_field_name("name")
                .or_else(|| find_child(node, "simple_identifier"))?,
        )
        .to_owned();
    let body = node
        .child_by_field_name("body")
        .or_else(|| find_child(node, "function_body"))?;
    let mut pool_params = Vec::new();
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
            if ctx.is_pool_type(&ty) {
                pool_params.push((pname.clone(), Some(idx)));
            }
            ctx.var_types.insert(pname, ty);
        }
        idx += 1;
    }
    Some(FuncIr {
        name,
        pool_params,
        shadowed_params: Vec::new(),
        body: stmts::extract_stmts(body, ctx),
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
        let mut cur = cur_node.walk();
        let children: Vec<_> = cur_node.named_children(&mut cur).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    None
}

pub(super) fn call_arg_nodes(call: Node<'_>) -> Vec<Node<'_>> {
    let Some(suffix) =
        find_child(call, "call_suffix").or_else(|| find_child(call, "constructor_suffix"))
    else {
        return Vec::new();
    };
    let Some(args) = find_child(suffix, "value_arguments") else {
        return Vec::new();
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .filter(|c| c.kind() == "value_argument")
        .filter_map(|arg| {
            let mut acur = arg.walk();
            arg.child_by_field_name("value")
                .or_else(|| arg.named_children(&mut acur).last())
        })
        .collect()
}
