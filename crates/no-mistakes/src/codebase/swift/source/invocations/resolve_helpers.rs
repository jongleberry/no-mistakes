use super::types::{SwiftFileInvocations, SwiftLocalBinding, SwiftLocalKind, SwiftTypeAlias};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use std::path::{Path, PathBuf};

pub(super) type TargetPair = (
    ResolvedCallTarget,
    Option<(PathBuf, String)>,
    InvocationKind,
);
pub(super) type SwiftDeclIndex =
    crate::fx::FxHashMap<(Option<String>, String), Vec<(PathBuf, String)>>;
pub(super) type SwiftTypeIndex = crate::fx::FxHashMap<(Option<String>, String), Vec<PathBuf>>;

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

pub(super) fn visible_swift_targets(facts: &SwiftFactMap, file: &SwiftFileFacts) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(t) = &file.target {
        out.push(t.clone());
        for pkg in &facts.packages {
            if let Some(meta) = pkg.targets.get(t) {
                for dep in &meta.dependencies {
                    if !out.contains(dep) {
                        out.push(dep.clone());
                    }
                }
            }
        }
    }
    for imp in &file.imports {
        if facts.files_by_target.contains_key(imp) && !out.contains(imp) {
            out.push(imp.clone());
        }
    }
    out
}

pub(super) fn lookup_local<'a>(
    file: &'a SwiftFileInvocations,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a SwiftLocalBinding> {
    let mut block = Some(start_block);
    while let Some(id) = block {
        if let Some(found) = file.locals.iter().rev().find(|b| {
            b.block_id == id
                && b.name == name
                && (matches!(b.kind, SwiftLocalKind::LocalFn { .. }) || b.declared_at <= offset)
        }) {
            return Some(found);
        }
        block = file.block_parents.get(id).copied().flatten();
    }
    None
}

pub(super) fn expand_typealias(
    file: &SwiftFileInvocations,
    start_block: usize,
    raw: &str,
) -> String {
    let (head, rest) = raw
        .split_once('.')
        .map_or((raw, None), |(h, r)| (h, Some(r)));
    let mut block = Some(start_block);
    while let Some(id) = block {
        if let Some(SwiftTypeAlias { target, .. }) = file
            .typealiases
            .iter()
            .rev()
            .find(|t| t.block_id == id && t.alias == head)
        {
            return rest.map_or_else(|| target.clone(), |tail| format!("{target}.{tail}"));
        }
        block = file.block_parents.get(id).copied().flatten();
    }
    raw.to_string()
}
