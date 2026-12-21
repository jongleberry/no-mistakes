use super::types::{CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use std::path::PathBuf;

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

pub(super) enum RepoDeclLookup {
    Found(TargetPair),
    Ambiguous,
    NotFound,
}

pub(super) fn lookup_local<'a>(
    file: &'a CSharpFileInvocations,
    index: &ScopedBindingIndex<'a, CSharpLocalBinding>,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a CSharpLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| {
        matches!(b.kind, CSharpLocalKind::LocalFn { .. }) || b.declared_at <= offset
    })
}

pub(super) fn lookup_member_local<'a>(
    file: &'a CSharpFileInvocations,
    index: &ScopedBindingIndex<'a, CSharpLocalBinding>,
    start_block: usize,
    name: &str,
) -> Option<&'a CSharpLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| b.is_member)
}

pub(super) fn namespace_visible(
    directive_ns: Option<&str>,
    is_global: bool,
    call_ns: Option<&str>,
) -> bool {
    if is_global {
        return true;
    }
    match (directive_ns, call_ns) {
        (None, _) => true,
        (Some(d), Some(c)) => c == d || c.strip_prefix(d).is_some_and(|r| r.starts_with('.')),
        (Some(_), None) => false,
    }
}

pub(super) fn split_ns_export(fq: &str) -> (String, String) {
    let parts: Vec<&str> = fq.split('.').collect();
    if parts.len() >= 3 {
        let split_at = parts.len() - 2;
        (parts[..split_at].join("."), parts[split_at..].join("."))
    } else if let Some((ns, sym)) = fq.rsplit_once('.') {
        (ns.to_string(), sym.to_string())
    } else {
        ("global".to_string(), fq.to_string())
    }
}

pub(super) fn split_external_target(fq: &str) -> TargetPair {
    let (specifier, export_path) = split_ns_export(fq);
    (
        ResolvedCallTarget::ModuleExport {
            specifier,
            export_path,
            repository_target: None,
            callable_id: None,
        },
        None,
    )
}
