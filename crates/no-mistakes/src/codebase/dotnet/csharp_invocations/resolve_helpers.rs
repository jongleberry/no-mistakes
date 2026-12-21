use super::types::{CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::PathBuf;

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

pub(super) fn lookup_local<'a>(
    file: &'a CSharpFileInvocations,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a CSharpLocalBinding> {
    crate::codebase::lang_frontends::native_syntax_gaps::lookup_scoped_binding(
        &file.block_parents,
        start_block,
        &file.locals,
        |b, id| {
            b.block_id == id
                && b.name == name
                && (matches!(b.kind, CSharpLocalKind::LocalFn { .. }) || b.declared_at <= offset)
        },
    )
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
