//! Go variable declarations.
use super::super::model::{push_binding_fallback, BindingKind, StmtIr};
use super::exprs::{extract_assign, literal_type};
use super::names::{hide, resolve};
use super::paths::{named_children, selector_path};
use super::receivers::base_type;
use super::scopes::is_package_level;
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn collect_package_vars(root: Node<'_>, ctx: &GoCtx<'_>) -> Vec<StmtIr> {
    let mut init = Vec::new();
    let mut cur = root.walk();
    for child in root.named_children(&mut cur) {
        if child.kind() == "var_declaration" {
            extract_var_decl(child, ctx, &mut init);
        }
    }
    // A value can call a function literal, which has variables of its own.
    resolve(&mut init);
    init
}

pub(super) fn extract_var_decl(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let package_level = is_package_level(node);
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
            let target = (name != "_").then(|| {
                if package_level {
                    out.push(StmtIr::Hide {
                        binding: name.clone(),
                        outer: None,
                        keeps_pools: false,
                    });
                    name
                } else {
                    hide(&name, spec, vals.is_empty(), out)
                }
            });
            if let Some(&val) = vals.get(idx) {
                extract_declaration(target, val, ty, ctx, out);
                continue;
            }
            let kind = ty.map_or(BindingKind::Unknown, |ty| ctx.classify_type(ty));
            if kind != BindingKind::Unknown || (package_level && ty.is_some()) {
                push_binding_fallback(target.clone(), kind, out);
            }
            if let Some(binding) = target {
                push_fields(&binding, ty.unwrap_or_default(), ctx, out);
                out.push(StmtIr::Declare {
                    binding,
                    source: None,
                });
            }
        }
    }
}

/// Lowers a new variable, already hidden, with a value, which decides its type when `ty` does not.
pub(super) fn extract_declaration<'a>(
    target: Option<String>,
    value: Node<'a>,
    ty: Option<&'a str>,
    ctx: &GoCtx<'a>,
    out: &mut Vec<StmtIr>,
) {
    let source = selector_path(value, ctx);
    if let Some(ty) = ty.filter(|_| source.is_some()) {
        // Other files of the package read this, because only this file knows the source.
        push_binding_fallback(target.clone(), ctx.classify_type(ty), out);
    }
    extract_assign(target.clone(), value, ty, ctx, out);
    let Some(binding) = target else {
        return;
    };
    let ty = ty.or_else(|| literal_type(value, ctx));
    out.push(StmtIr::Declare {
        binding: binding.clone(),
        source,
    });
    push_fields(&binding, ty.unwrap_or_default(), ctx, out);
}

/// Declares a receiver or a parameter with the fields of its struct type.
pub(super) fn declare_param(name: &str, ty: &str, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let binding = name.to_owned();
    out.push(StmtIr::Hide {
        binding: binding.clone(),
        outer: None,
        keeps_pools: false,
    });
    if ctx.classify_type(ty) == BindingKind::NonPool {
        out.push(StmtIr::NonPool { binding });
    }
    push_fields(name, ty, ctx, out);
}

/// Forgets what the hidden variable had in the fields that the type `ty` declares.
pub(super) fn clear_fields(var_name: &str, ty: &str, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    for (field, _) in struct_fields(ty, ctx) {
        let binding = format!("{var_name}.{field}");
        out.push(StmtIr::Clobber { binding });
    }
}

fn struct_fields<'a>(ty: &str, ctx: &'a GoCtx<'_>) -> &'a [(String, super::package::Field)] {
    let base = base_type(ty);
    let own = ctx.structs.get(base);
    let fields = own.or_else(|| ctx.package_structs.get(base));
    fields.map_or(&[], Vec::as_slice)
}

pub(super) fn push_fields(var_name: &str, ty: &str, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if let Some(&result) = ctx.begin_results.get(base_type(ty)) {
        out.push(StmtIr::GoBeginReceiver {
            binding: var_name.to_owned(),
            result,
        });
    }
    for (field, info) in struct_fields(ty, ctx) {
        let binding = format!("{var_name}.{field}");
        if let Some(result) = info.begin {
            out.push(StmtIr::GoBeginReceiver { binding, result });
            continue;
        }
        match info.kind {
            BindingKind::Pool => out.push(StmtIr::OpaquePool { binding }),
            BindingKind::NonPool => out.push(StmtIr::NonPool { binding }),
            BindingKind::Unknown => {}
        }
    }
}
