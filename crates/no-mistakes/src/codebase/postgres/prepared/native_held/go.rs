//! Go (pgxpool / database/sql) held-client extractor using tree-sitter-go.
use super::model::{FuncIr, ModuleIr, StmtIr};
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser};

mod decls;
mod exprs;
mod stmts;

pub(super) struct GoCtx<'a> {
    pub(super) src: &'a [u8],
    pub(super) imports: BTreeMap<String, String>,
    pub(super) pool_pkgs: Vec<String>,
    pub(super) structs: BTreeMap<String, Vec<(String, String)>>,
}

impl<'a> GoCtx<'a> {
    pub(super) fn text(&self, node: Node<'a>) -> &'a str {
        node.utf8_text(self.src).unwrap_or("")
    }

    pub(super) fn is_pool_type(&self, ty: &str) -> bool {
        let trimmed = ty.trim().trim_start_matches('*');
        let Some((pkg, name)) = trimmed.split_once('.') else {
            return false;
        };
        (self.pool_pkgs.iter().any(|p| p == pkg) && matches!(name, "Pool" | "DB"))
            || matches!(trimmed, "pgxpool.Pool" | "sql.DB")
    }

    pub(super) fn is_pool_ctor(&self, pkg: &str, method: &str) -> bool {
        (self.pool_pkgs.iter().any(|p| p == pkg) || matches!(pkg, "pgxpool" | "sql"))
            && matches!(method, "New" | "NewWithConfig" | "Open")
    }

    pub(super) fn external_modules(&self, pkg: &str) -> Vec<String> {
        let Some(path) = self.imports.get(pkg) else {
            return Vec::new();
        };
        if self.pool_pkgs.iter().any(|p| p == pkg) {
            return Vec::new();
        }
        let mut out = vec![path.clone()];
        if let Some(last) = path.rsplit('/').next() {
            if last != path {
                out.push(last.to_owned());
            }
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
                    .unwrap_or_else(|| raw.rsplit('/').next().unwrap_or(raw).to_owned());
                if raw.contains("pgxpool") || raw == "database/sql" {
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
                body.push(StmtIr::NonPool {
                    binding: rname.to_owned(),
                });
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
        let is_pool = ty.is_some_and(|t| ctx.is_pool_type(t));
        let mut pcur = param.walk();
        let names: Vec<_> = param
            .children_by_field_name("name", &mut pcur)
            .map(|n| ctx.text(n).to_owned())
            .collect();
        for pname in names {
            if is_pool {
                pool_params.push((pname, Some(idx)));
            } else {
                shadowed_params.push(pname.clone());
                body.push(StmtIr::NonPool {
                    binding: pname.clone(),
                });
                if let Some(ty) = ty {
                    decls::seed_struct_fields(&pname, ty, ctx, &mut body);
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

pub(super) fn selector_path(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    if node.kind() == "identifier" {
        return Some(ctx.text(node).to_owned());
    }
    if node.kind() == "selector_expression" {
        let base = selector_path(node.child_by_field_name("operand")?, ctx)?;
        let field = ctx.text(node.child_by_field_name("field")?);
        return Some(format!("{base}.{field}"));
    }
    None
}

pub(super) fn selector_call(call: Node<'_>, ctx: &GoCtx<'_>) -> Option<(String, String)> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "selector_expression" {
        return None;
    }
    let operand = selector_path(func.child_by_field_name("operand")?, ctx)?;
    let field = ctx.text(func.child_by_field_name("field")?).to_owned();
    Some((operand, field))
}
