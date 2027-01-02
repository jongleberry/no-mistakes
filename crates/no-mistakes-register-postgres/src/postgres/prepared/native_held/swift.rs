//! Swift (PostgresNIO) held-client extractor using tree-sitter-swift.
use super::model::{BindingKind, FuncIr, ModuleIr, StmtIr};
use no_mistakes_rule_kernel::syntax::{
    has_syntax_error, unparsed_file_message, SWIFT_PARSE_FAILURE,
};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod control;
mod do_stmt;
mod driver;
mod error_names;
mod exprs;
mod helpers;
mod stmts;
mod types;
pub(super) use helpers::{find_child, find_descendant};

pub(super) struct SwiftCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) imports: BTreeSet<String>,
    pub(super) var_types: BTreeMap<String, String>,
    pub(super) stored_props: BTreeSet<String>,
    error_names: &'a [error_names::ErrorName],
    /// Whether the expression being lowered is covered by `try`.
    pub(super) in_try: bool,
}

impl<'a> SwiftCtx<'a> {
    fn new(
        src: &'a [u8],
        imports: &BTreeSet<String>,
        error_names: &'a [error_names::ErrorName],
    ) -> Self {
        Self {
            src,
            imports: imports.clone(),
            var_types: BTreeMap::new(),
            stored_props: BTreeSet::new(),
            error_names,
            in_try: false,
        }
    }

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
    let mut imports = BTreeSet::new();
    let mut fn_nodes = Vec::new();
    let mut top_items = Vec::new();
    control::walk_swift(
        tree.root_node(),
        source.as_bytes(),
        &[],
        &mut imports,
        &mut top_items,
        &mut fn_nodes,
    );
    let imports_driver = imports.iter().any(|name| driver::is_driver(name));
    if has_syntax_error(tree.root_node()) {
        return if imports_driver {
            let goal = "this check can verify the file";
            Err(unparsed_file_message(SWIFT_PARSE_FAILURE, goal))
        } else {
            Ok(ModuleIr::default())
        };
    }
    fn_nodes.sort_by_key(|(n, _)| n.start_byte());
    let error_names = error_names::collect(tree.root_node(), source.as_bytes());
    let mut init_ctx = SwiftCtx::new(source.as_bytes(), &imports, &error_names);
    let (init, top_body) = helpers::lower_top_items(top_items, &mut init_ctx);
    let mut funcs = Vec::new();
    if !top_body.is_empty() {
        funcs.push(FuncIr {
            name: "<top-level>".to_owned(),
            pool_params: Vec::new(),
            shadowed_params: Vec::new(),
            body: top_body,
        });
    }
    for (node, props) in fn_nodes {
        let mut ctx = SwiftCtx::new(source.as_bytes(), &imports, &error_names);
        if let Some(func) = extract_func(node, &props, &mut ctx) {
            funcs.push(func);
        }
    }
    Ok(ModuleIr {
        imports_driver,
        init,
        funcs,
        handoffs: Default::default(),
    })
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
