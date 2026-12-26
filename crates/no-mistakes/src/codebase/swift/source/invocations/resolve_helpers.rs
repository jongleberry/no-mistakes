use super::types::{SwiftFileInvocations, SwiftLocalBinding, SwiftLocalKind, SwiftTypeAlias};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

pub(super) use super::types::{SwiftLookup, TargetPair};

pub(super) fn repo_target(
    origin_file: &Path,
    target_file: &Path,
    target_name: Option<&str>,
    scope: &str,
    kind: InvocationKind,
) -> TargetPair {
    let pair = (target_file.to_path_buf(), scope.to_string());
    if target_file == origin_file {
        (
            ResolvedCallTarget::RepositoryFunction {
                file: target_file.to_path_buf(),
                scope: scope.to_string(),
            },
            Some(pair),
            kind,
        )
    } else {
        let specifier = target_name.unwrap_or("Swift").to_string();
        (
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path: scope.to_string(),
                repository_target: Some(pair.clone()),
                callable_id: None,
            },
            Some(pair),
            kind,
        )
    }
}

pub(super) fn lookup_local<'a>(
    file: &'a SwiftFileInvocations,
    index: &crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex<
        'a,
        SwiftLocalBinding,
    >,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a SwiftLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| {
        matches!(b.kind, SwiftLocalKind::LocalFn { .. }) || b.declared_at <= offset
    })
}

pub(super) fn expand_typealias<'a>(
    file: &'a SwiftFileInvocations,
    index: &crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex<
        'a,
        SwiftTypeAlias,
    >,
    start_block: usize,
    raw: &str,
) -> String {
    let (head, rest) = raw
        .split_once('.')
        .map_or((raw, None), |(h, r)| (h, Some(r)));
    if let Some(SwiftTypeAlias { target, .. }) =
        index.lookup(&file.block_parents, start_block, head, |_| true)
    {
        return rest.map_or_else(|| target.clone(), |tail| format!("{target}.{tail}"));
    }
    raw.to_string()
}
