//! Calls of a Go function literal: `func(s *Store) { ... }(store)`, also after `go` and `defer`.
use super::super::model::{BindingKind, StmtIr, SCOPED};
use super::decls::{clear_fields, push_fields};
use super::names::hide;
use super::paths::{call_arg_names, named_children};
use super::stmts::extract_block;
use super::GoCtx;
use tree_sitter::Node;

/// Lowers the body with its parameters, whose names end with the literal.
pub(super) fn lower_literal_call(
    literal: Node<'_>,
    call: Node<'_>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let Some(block) = literal.child_by_field_name("body") else {
        return;
    };
    let mut body = Vec::new();
    bind_params(literal, call, ctx, &mut body);
    body.extend(extract_block(block, ctx));
    out.push(StmtIr::Block {
        body,
        runs_defers: true,
        propagates_return: false,
    });
}

/// Gives the parameters the values of the arguments.
fn bind_params(literal: Node<'_>, call: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(params) = literal.child_by_field_name("parameters") else {
        return;
    };
    let mut args = call_arg_names(call, ctx).into_iter();
    // The arguments use the names around the literal, so no parameter is declared before all of
    // them are read.
    let mut declarations = Vec::new();
    let params = named_children(params).into_iter();
    for param in params.filter(|param| param.kind() != "comment") {
        let ty = param.child_by_field_name("type");
        let ty = ty.map(|ty| ctx.text(ty)).unwrap_or_default();
        let mut cursor = param.walk();
        let names: Vec<_> = param
            .children_by_field_name("name", &mut cursor)
            .map(|name| ctx.text(name))
            .collect();
        if names.is_empty() {
            args.next();
        }
        for name in names {
            let source = args.next().flatten();
            if name == "_" {
                continue;
            }
            let binding = hide(name, literal, false, out);
            out.push(param_value(binding.clone(), source.clone(), ty, ctx));
            // The declared type shows the fields. Known fields of the argument then replace them.
            clear_fields(&binding, ty, ctx, out);
            push_fields(&binding, ty, ctx, out);
            let source = source.map(|source| argument_fields(&binding, source, out));
            declarations.push(StmtIr::Declare { binding, source });
        }
    }
    out.extend(declarations);
}

/// Keeps the fields of an argument under a name that no parameter hides, and returns that name.
fn argument_fields(parameter: &str, source: String, out: &mut Vec<StmtIr>) -> String {
    let binding = format!("<argument:{}>", parameter.replace(SCOPED, ":"));
    out.push(StmtIr::Hide {
        binding: binding.clone(),
        outer: None,
        keeps_pools: false,
    });
    out.push(StmtIr::Declare {
        binding: binding.clone(),
        source: Some(source),
    });
    binding
}

/// An argument that is no variable or field leaves only the declared type.
fn param_value(binding: String, source: Option<String>, ty: &str, ctx: &GoCtx<'_>) -> StmtIr {
    if let Some(source) = source {
        return StmtIr::Copy { binding, source };
    }
    match ctx.classify_type(ty) {
        BindingKind::Pool => StmtIr::OpaquePool { binding },
        BindingKind::NonPool => StmtIr::NonPool { binding },
        BindingKind::Unknown => StmtIr::Clobber { binding },
    }
}
