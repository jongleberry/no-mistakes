//! Go struct-field, package-variable, and control-statement helpers.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::{extract_assign, extract_expr_effects};
use super::stmts::extract_stmt;
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn collect_structs(root: Node<'_>, ctx: &mut GoCtx<'_>) {
    let mut cur = root.walk();
    for child in root.named_children(&mut cur) {
        if child.kind() != "type_declaration" {
            continue;
        }
        let mut tcur = child.walk();
        for spec in child.named_children(&mut tcur) {
            if spec.kind() != "type_spec" {
                continue;
            }
            let (Some(name_node), Some(ty_node)) = (
                spec.child_by_field_name("name"),
                spec.child_by_field_name("type"),
            ) else {
                continue;
            };
            if ty_node.kind() != "struct_type" {
                continue;
            }
            let (fields, has_embedded) = collect_struct_fields(ty_node, ctx);
            let name = ctx.text(name_node).to_owned();
            if !has_embedded {
                ctx.concrete_structs.insert(name.clone());
            }
            ctx.structs.insert(name, fields);
        }
    }
}

fn collect_struct_fields(struct_node: Node<'_>, ctx: &GoCtx<'_>) -> (Vec<(String, String)>, bool) {
    let mut out = Vec::new();
    let mut has_embedded = false;
    let mut cur = struct_node.walk();
    for child in struct_node.named_children(&mut cur) {
        if child.kind() != "field_declaration_list" {
            continue;
        }
        let mut fcur = child.walk();
        for field in child.named_children(&mut fcur) {
            if field.kind() != "field_declaration" {
                continue;
            }
            let Some(ty) = field
                .child_by_field_name("type")
                .map(|t| ctx.text(t).to_owned())
            else {
                continue;
            };
            let mut ncur = field.walk();
            let names: Vec<_> = field.children_by_field_name("name", &mut ncur).collect();
            has_embedded |= names.is_empty();
            for name in names {
                out.push((ctx.text(name).to_owned(), ty.clone()));
            }
        }
    }
    (out, has_embedded)
}

pub(super) fn collect_package_vars(root: Node<'_>, ctx: &GoCtx<'_>) -> Vec<StmtIr> {
    let mut init = Vec::new();
    let mut cur = root.walk();
    for child in root.named_children(&mut cur) {
        if child.kind() == "var_declaration" {
            extract_var_decl(child, ctx, &mut init);
        }
    }
    init
}

pub(super) fn extract_var_decl(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut cur = node.walk();
    for spec in node.named_children(&mut cur) {
        if spec.kind() != "var_spec" {
            continue;
        }
        let ty = spec.child_by_field_name("type").map(|t| ctx.text(t));
        let mut ncur = spec.walk();
        let names: Vec<_> = spec
            .children_by_field_name("name", &mut ncur)
            .map(|n| ctx.text(n).to_owned())
            .collect();
        let vals: Vec<_> = spec
            .child_by_field_name("value")
            .map(|v| {
                let mut vcur = v.walk();
                v.named_children(&mut vcur).collect()
            })
            .unwrap_or_default();
        for (idx, name) in names.into_iter().enumerate() {
            let target = (name != "_").then_some(name);
            if let Some(&val) = vals.get(idx) {
                extract_assign(target, val, ty, ctx, out);
            } else if let (Some(binding), Some(ty)) = (target, ty) {
                match ctx.classify_type(ty) {
                    BindingKind::Pool => out.push(StmtIr::OpaquePool { binding }),
                    BindingKind::NonPool => out.push(StmtIr::NonPool { binding }),
                    BindingKind::Unknown => {}
                }
            }
        }
    }
}

pub(super) fn seed_struct_fields(var_name: &str, ty: &str, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let base = ty.trim().trim_start_matches('*');
    let Some(fields) = ctx.structs.get(base) else {
        return;
    };
    for (field, fty) in fields {
        let binding = format!("{var_name}.{field}");
        match ctx.classify_type(fty) {
            BindingKind::Pool => out.push(StmtIr::OpaquePool { binding }),
            BindingKind::NonPool => out.push(StmtIr::NonPool { binding }),
            BindingKind::Unknown => {}
        }
    }
}

pub(super) fn extract_switch(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut scoped = Vec::new();
    let has_init = node.child_by_field_name("initializer").is_some();
    let dest: &mut Vec<StmtIr> = if has_init { &mut scoped } else { &mut *out };
    if let Some(init) = node.child_by_field_name("initializer") {
        extract_stmt(init, ctx, dest);
    }
    if let Some(val) = node.child_by_field_name("value") {
        extract_expr_effects(val, ctx, dest);
    }
    let mut arms = Vec::new();
    let mut exhaustive = false;
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        match child.kind() {
            "expression_case" | "type_case" => {
                let mut arm = Vec::new();
                let val_id = child.child_by_field_name("value").map(|v| v.id());
                if let Some(val) = child.child_by_field_name("value") {
                    extract_expr_effects(val, ctx, &mut arm);
                }
                let mut case_walk = child.walk();
                for stmt in child.named_children(&mut case_walk) {
                    if Some(stmt.id()) != val_id {
                        extract_stmt(stmt, ctx, &mut arm);
                    }
                }
                arms.push(arm);
            }
            "default_case" => {
                exhaustive = true;
                let mut arm = Vec::new();
                let mut case_walk = child.walk();
                for stmt in child.named_children(&mut case_walk) {
                    extract_stmt(stmt, ctx, &mut arm);
                }
                arms.push(arm);
            }
            _ => {}
        }
    }
    dest.push(StmtIr::Branch { arms, exhaustive });
    if has_init {
        out.push(StmtIr::Block {
            body: scoped,
            runs_defers: false,
            propagates_return: true,
        });
    }
}

pub(super) fn extract_select(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut arms = Vec::new();
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        match child.kind() {
            "communication_case" | "default_case" => {
                let mut arm = Vec::new();
                let mut case_walk = child.walk();
                for stmt in child.named_children(&mut case_walk) {
                    extract_stmt(stmt, ctx, &mut arm);
                }
                arms.push(arm);
            }
            _ => {}
        }
    }
    out.push(StmtIr::Branch {
        exhaustive: !arms.is_empty(),
        arms,
    });
}
