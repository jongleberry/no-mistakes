//! Go (pgxpool / database/sql) held-client extractor using tree-sitter-go.
use super::model::{BindingKind, FuncIr, ModuleIr, StmtIr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod decls;
mod exprs;
mod paths;
mod stmts;
mod types;
use paths::default_go_pkg_name;

pub(super) struct GoCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) imports: BTreeMap<String, String>,
    pub(super) pool_pkgs: Vec<String>,
    pub(super) structs: BTreeMap<String, Vec<(String, String)>>,
    pub(super) concrete_structs: BTreeSet<String>,
}

impl<'a> GoCtx<'a> {
    pub(super) fn text(&self, node: Node<'a>) -> &'a str {
        node.utf8_text(self.src).unwrap_or("")
    }

    pub(super) fn has_driver_import(&self) -> bool {
        !self.pool_pkgs.is_empty()
    }

    pub(super) fn classify_type(&self, ty: &str) -> BindingKind {
        types::classify_type(ty, self)
    }

    pub(super) fn is_pool_ctor(&self, pkg: &str, method: &str) -> bool {
        self.pool_pkgs.iter().any(|p| p == pkg)
            && matches!(method, "New" | "NewWithConfig" | "Open")
    }

    pub(super) fn is_sync_ctor(&self, pkg: &str) -> bool {
        self.imports
            .get(pkg)
            .is_some_and(|path| types::is_go_non_pool_pkg(path))
    }

    pub(super) fn external_modules(&self, pkg: &str) -> Vec<String> {
        let Some(path) = self.imports.get(pkg) else {
            return Vec::new();
        };
        if self.pool_pkgs.iter().any(|p| p == pkg) {
            return Vec::new();
        }
        let mut out = vec![path.clone()];
        let short = default_go_pkg_name(path);
        if short != path {
            out.push(short.to_owned());
        }
        if pkg != path && !out.iter().any(|m| m == pkg) {
            out.push(pkg.to_owned());
        }
        out
    }
}

pub(super) fn extract(source: &str) -> Result<ModuleIr, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .map_err(|e| format!("Could not initialize Go parser: {e}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "Could not parse Go source".to_owned())?;
    if tree.root_node().has_error() {
        return Err("Could not parse Go source".to_owned());
    }
    let mut ctx = GoCtx {
        src: source.as_bytes(),
        imports: BTreeMap::new(),
        pool_pkgs: Vec::new(),
        structs: BTreeMap::new(),
        concrete_structs: BTreeSet::new(),
    };
    collect_imports(tree.root_node(), &mut ctx);
    decls::collect_structs(tree.root_node(), &mut ctx);
    let init = decls::collect_package_vars(tree.root_node(), &ctx);
    let mut funcs = Vec::new();
    let mut cursor = tree.root_node().walk();
    for child in tree.root_node().named_children(&mut cursor) {
        if matches!(child.kind(), "function_declaration" | "method_declaration") {
            if let Some(func) = extract_func(child, &ctx) {
                funcs.push(func);
            }
        }
    }
    paths::collect_var_func_literals(tree.root_node(), &ctx, &mut funcs);
    Ok(ModuleIr { init, funcs })
}

fn collect_imports(root: Node<'_>, ctx: &mut GoCtx<'_>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_spec" {
            if let Some(path_node) = node.child_by_field_name("path") {
                let raw = ctx.text(path_node).trim_matches('"').trim_matches('`');
                let alias = node
                    .child_by_field_name("name")
                    .map(|n| ctx.text(n).to_owned())
                    .unwrap_or_else(|| default_go_pkg_name(raw).to_owned());
                if types::is_pg_pool_import(raw) {
                    ctx.pool_pkgs.push(alias.clone());
                }
                ctx.imports.insert(alias, raw.to_owned());
            }
            continue;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
}

fn extract_func(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<FuncIr> {
    let name = ctx.text(node.child_by_field_name("name")?).to_owned();
    extract_func_with_name(name, node, ctx)
}

pub(super) fn extract_func_with_name(
    name: String,
    node: Node<'_>,
    ctx: &GoCtx<'_>,
) -> Option<FuncIr> {
    let params_node = node.child_by_field_name("parameters")?;
    let body_node = node.child_by_field_name("body")?;
    let mut pool_params = Vec::new();
    let mut shadowed_params = Vec::new();
    let mut body = Vec::new();
    if let Some(recv_node) = node.child_by_field_name("receiver") {
        let mut rcur = recv_node.walk();
        for param in recv_node.named_children(&mut rcur) {
            if let (Some(rname), Some(rty)) = (
                param.child_by_field_name("name").map(|n| ctx.text(n)),
                param.child_by_field_name("type").map(|t| ctx.text(t)),
            ) {
                shadowed_params.push(rname.to_owned());
                if ctx.classify_type(rty) == BindingKind::NonPool {
                    body.push(StmtIr::NonPool {
                        binding: rname.to_owned(),
                    });
                }
                decls::seed_struct_fields(rname, rty, ctx, &mut body);
            }
        }
    }
    let mut idx = 0usize;
    let mut cursor = params_node.walk();
    for param in params_node.named_children(&mut cursor) {
        if param.kind() != "parameter_declaration" {
            continue;
        }
        let ty = param.child_by_field_name("type").map(|t| ctx.text(t));
        let kind = ty.map_or(BindingKind::Unknown, |t| ctx.classify_type(t));
        let mut pcur = param.walk();
        let names: Vec<_> = param
            .children_by_field_name("name", &mut pcur)
            .map(|n| ctx.text(n).to_owned())
            .collect();
        for pname in names {
            match kind {
                BindingKind::Pool => pool_params.push((pname, Some(idx))),
                BindingKind::NonPool => {
                    shadowed_params.push(pname.clone());
                    body.push(StmtIr::NonPool {
                        binding: pname.clone(),
                    });
                    if let Some(ty) = ty {
                        decls::seed_struct_fields(&pname, ty, ctx, &mut body);
                    }
                }
                BindingKind::Unknown => {
                    shadowed_params.push(pname.clone());
                    if let Some(ty) = ty {
                        decls::seed_struct_fields(&pname, ty, ctx, &mut body);
                    }
                }
            }
            idx += 1;
        }
    }
    body.extend(stmts::extract_block(body_node, ctx));
    Some(FuncIr {
        name,
        pool_params,
        shadowed_params,
        body,
    })
}
