use super::types::{
    RustCallableDecl, RustFileInvocations, RustLocalBinding, RustLocalKind, RustUseBinding,
};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;

pub(super) enum RustDeclLookup<'a> {
    Found(&'a RustCallableDecl),
    Ambiguous(Vec<&'a RustCallableDecl>),
    NotFound,
}

pub(super) fn match_decl<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    remaining: &[String],
) -> RustDeclLookup<'a> {
    match_decl_in_block(parsed, mod_path, None, remaining)
}

pub(super) fn match_decl_in_block<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    block_id: Option<usize>,
    remaining: &[String],
) -> RustDeclLookup<'a> {
    let block_ok = |decl: &RustCallableDecl| block_id.is_none_or(|b| decl.block_id == b);
    let matches: Vec<&'a RustCallableDecl> = match remaining {
        [fn_name] => parsed
            .decls
            .iter()
            .filter(|d| {
                !d.is_local_fn
                    && d.mod_path == mod_path
                    && block_ok(d)
                    && d.owner_type.is_none()
                    && d.name == *fn_name
            })
            .collect(),
        [ty_name, method_name] => parsed
            .decls
            .iter()
            .filter(|d| {
                !d.is_local_fn
                    && d.mod_path == mod_path
                    && block_ok(d)
                    && d.owner_type.as_deref() == Some(ty_name.as_str())
                    && d.name == *method_name
            })
            .collect(),
        _ => return RustDeclLookup::NotFound,
    };
    match matches.as_slice() {
        [] => RustDeclLookup::NotFound,
        [only] => RustDeclLookup::Found(only),
        _ => RustDeclLookup::Ambiguous(matches),
    }
}

pub(super) fn lookup_local<'a>(
    parsed: &'a RustFileInvocations,
    index: &ScopedBindingIndex<'a, RustLocalBinding>,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a RustLocalBinding> {
    index.lookup(&parsed.block_parents, start_block, name, |b| {
        matches!(b.kind, RustLocalKind::LocalFn { .. }) || b.declared_at <= offset
    })
}

pub(super) fn lookup_use<'a>(
    parsed: &'a RustFileInvocations,
    index: &ScopedBindingIndex<'a, RustUseBinding>,
    mod_path: &[String],
    start_block: usize,
    alias: &str,
) -> Option<&'a RustUseBinding> {
    index.lookup(&parsed.block_parents, start_block, alias, |u| {
        u.mod_path == mod_path
    })
}

pub(super) fn is_prelude_call(head: &str, rest: &[String]) -> bool {
    match rest {
        [] => matches!(head, "Ok" | "Err" | "Some"),
        [member] => {
            is_inherent_constructor(head, member)
                || matches!(
                    (head, member.as_str()),
                    ("Vec" | "String" | "Box", "from" | "default")
                )
        }
        _ => false,
    }
}

pub(super) fn is_inherent_constructor(owner: &str, member: &str) -> bool {
    matches!(
        (owner, member),
        ("Vec" | "String" | "Box", "new")
            | ("Vec" | "String", "with_capacity")
            | ("Option", "Some")
            | ("Result", "Ok" | "Err")
    )
}

/// Shared head-of-path decision for a `use` binding, used by both the item
/// resolver (`resolve_path_inner`) and the type/module resolver
/// (`resolve_type_path`) so precedence rules live in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UseHeadDecision {
    /// Expand the head through the binding's segments.
    Expand,
    /// A local module or item of the same name takes precedence over a
    /// self-referential binding (`mod config; use config::config;`).
    PreferLocal,
    /// A top-level binding and a local item collide without a namespace rule
    /// to separate them.
    Collision,
}

pub(super) fn decide_use_head(
    binding: &RustUseBinding,
    head: &str,
    rest_non_empty: bool,
    has_local: bool,
) -> UseHeadDecision {
    let self_referential = binding.segments.first().map(String::as_str) == Some(head);
    if has_local && self_referential && rest_non_empty {
        return UseHeadDecision::PreferLocal;
    }
    if binding.block_id == 0 && has_local && !self_referential {
        return UseHeadDecision::Collision;
    }
    UseHeadDecision::Expand
}
