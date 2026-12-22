use super::types::{SwiftFileInvocations, SwiftLocalBinding, SwiftLocalKind, SwiftTypeAlias};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use std::path::{Path, PathBuf};

pub(super) use super::types::{SwiftDeclIndex, SwiftLookup, SwiftTypeIndex, TargetPair};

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
    let mut out: Vec<String> = file.target.iter().cloned().collect();
    let mut queue: Vec<String> = file
        .invocations
        .whole_module_imports
        .iter()
        .filter(|imp| facts.files_by_target.contains_key(*imp) && !out.contains(*imp))
        .cloned()
        .collect();
    out.extend(queue.iter().cloned());
    let mut idx = 0;
    while let Some(current) = queue.get(idx).cloned() {
        idx += 1;
        for path in facts.files_by_target.get(&current).into_iter().flatten() {
            for reexport in facts
                .files
                .get(path)
                .into_iter()
                .flat_map(|f| &f.invocations.exported_imports)
            {
                if facts.files_by_target.contains_key(reexport) && !out.contains(reexport) {
                    out.push(reexport.clone());
                    queue.push(reexport.clone());
                }
            }
        }
    }
    out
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

pub(super) fn lookup_member_local<'a>(
    file: &'a SwiftFileInvocations,
    index: &crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex<
        'a,
        SwiftLocalBinding,
    >,
    start_block: usize,
    name: &str,
) -> Option<&'a SwiftLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| b.is_member)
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

impl super::resolve::FileResolveCtx<'_> {
    pub(super) fn resolve_qualified(
        &self,
        module: &str,
        symbol: &str,
        kind: InvocationKind,
    ) -> TargetPair {
        let whole_visible = self.visible_targets.iter().any(|t| t == module);
        let scoped_visible = self.file.invocations.scoped_imports.iter().any(|si| {
            si.module == module
                && (si.symbol == symbol
                    || symbol
                        .strip_prefix(&si.symbol)
                        .is_some_and(|rest| rest.starts_with('.')))
        });
        if whole_visible || scoped_visible {
            if let Some(candidates) = self
                .decls_by_target
                .get(&(Some(module.to_string()), symbol.to_string()))
            {
                return match candidates.as_slice() {
                    [(target_file, scope)] => {
                        repo_target(&self.file.path, target_file, Some(module), scope, kind)
                    }
                    _ => (ResolvedCallTarget::Unknown, None, kind),
                };
            }
            if let Some(candidates) = self
                .decls_by_target
                .get(&(Some(module.to_string()), format!("{symbol}.init")))
            {
                return match candidates.as_slice() {
                    [(target_file, scope)] => repo_target(
                        &self.file.path,
                        target_file,
                        Some(module),
                        scope,
                        InvocationKind::Construct,
                    ),
                    _ => (ResolvedCallTarget::Unknown, None, InvocationKind::Construct),
                };
            }
            if let Some(files) = self
                .types_by_target
                .get(&(Some(module.to_string()), symbol.to_string()))
            {
                return match files.as_slice() {
                    [target_file] => repo_target(
                        &self.file.path,
                        target_file,
                        Some(module),
                        symbol,
                        InvocationKind::Construct,
                    ),
                    _ => (ResolvedCallTarget::Unknown, None, kind),
                };
            }
        }
        if self
            .file
            .invocations
            .whole_module_imports
            .iter()
            .any(|imp| imp == module)
            || scoped_visible
        {
            return (
                ResolvedCallTarget::ModuleExport {
                    specifier: module.to_string(),
                    export_path: symbol.to_string(),
                    repository_target: None,
                    callable_id: None,
                },
                None,
                kind,
            );
        }
        (ResolvedCallTarget::Unknown, None, kind)
    }
}
