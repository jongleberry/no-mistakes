//! Go struct-field and package-variable helpers.
use super::super::model::{push_binding_fallback, BindingKind, StmtIr};
use super::exprs::extract_assign;
use super::package::StructFields;
use super::paths::named_children;
use super::GoCtx;
use tree_sitter::Node;

pub(super) struct StructDecl {
    pub(super) name: String,
    /// The name and the type of each field.
    fields: Vec<(String, String)>,
    pub(super) has_embedded: bool,
}

pub(super) fn collect_structs(root: Node<'_>, ctx: &GoCtx<'_>) -> Vec<StructDecl> {
    let mut structs = Vec::new();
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
            structs.push(StructDecl {
                name: ctx.text(name_node).to_owned(),
                fields,
                has_embedded,
            });
        }
    }
    structs
}

pub(super) fn classify_fields(structs: &[StructDecl], ctx: &GoCtx<'_>) -> StructFields {
    let classify = |(field, ty): &(String, String)| (field.clone(), ctx.classify_type(ty));
    structs
        .iter()
        .map(|decl| {
            let fields = decl.fields.iter().map(classify).collect();
            (decl.name.clone(), fields)
        })
        .collect()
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
    for spec in named_children(node) {
        if spec.kind() == "var_spec_list" {
            // The lines of `var ( ... )`.
            extract_var_decl(spec, ctx, out);
            continue;
        }
        if spec.kind() != "var_spec" {
            continue;
        }
        let ty = spec.child_by_field_name("type").map(|t| ctx.text(t));
        let vals: Vec<_> = spec
            .child_by_field_name("value")
            .map(|v| {
                let mut vcur = v.walk();
                v.named_children(&mut vcur).collect()
            })
            .unwrap_or_default();
        let mut ncur = spec.walk();
        for (idx, name) in spec
            .children_by_field_name("name", &mut ncur)
            .map(|n| ctx.text(n).to_owned())
            .enumerate()
        {
            let target = (name != "_").then_some(name);
            if let Some(&val) = vals.get(idx) {
                extract_assign(target, val, ty, ctx, out);
            } else if let Some(ty) = ty {
                // Also without a known type, a new name hides the one of the package.
                push_binding_fallback(target, ctx.classify_type(ty), out);
            }
        }
    }
}

pub(super) fn seed_struct_fields(var_name: &str, ty: &str, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let base = ty.trim().trim_start_matches('*');
    let own = ctx.structs.get(base);
    let Some(fields) = own.or_else(|| ctx.package_structs.get(base)) else {
        return;
    };
    for (field, kind) in fields {
        let binding = format!("{var_name}.{field}");
        match kind {
            BindingKind::Pool => out.push(StmtIr::OpaquePool { binding }),
            BindingKind::NonPool => out.push(StmtIr::NonPool { binding }),
            BindingKind::Unknown => {}
        }
    }
}
