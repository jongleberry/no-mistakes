//! Path normalization and direct-import lookup helpers for `EntryMap`.
use crate::held_client::model::{
    ArgExpr, FileId, FileProjection, ImportBinding, ImportKind, ProjectProjection,
};
use rustc_hash::FxHashMap;
use std::path::Path;

pub(in crate::held_client) struct PathIndex<'a> {
    exact: FxHashMap<&'a str, FileId>,
    stripped: FxHashMap<&'a str, Vec<FileId>>,
}

impl<'a> PathIndex<'a> {
    pub(in crate::held_client) fn build(project: &'a ProjectProjection) -> Self {
        let mut exact = FxHashMap::default();
        let mut stripped: FxHashMap<&'a str, Vec<FileId>> = FxHashMap::default();
        for (idx, file) in project.files.iter().enumerate() {
            let id = FileId(idx as u32);
            let path = file.path.as_str();
            exact.insert(path, id);
            stripped.entry(strip_module_ext(path)).or_default().push(id);
        }
        Self { exact, stripped }
    }

    pub(in crate::held_client) fn resolve(&self, module: &str) -> (&[FileId], bool) {
        if let Some(id) = self.exact.get(module) {
            return (std::slice::from_ref(id), true);
        }
        let files = self
            .stripped
            .get(strip_module_ext(module.trim_end_matches('/')))
            .map_or(&[][..], Vec::as_slice);
        (files, false)
    }
}

pub(in crate::held_client) fn strip_module_ext(path: &str) -> &str {
    let stripped = [".tsx", ".ts", ".mts", ".cts", ".jsx", ".js", ".mjs", ".cjs"]
        .iter()
        .find_map(|ext| path.strip_suffix(ext))
        .unwrap_or(path);
    stripped.strip_suffix("/index").unwrap_or(stripped)
}

pub(in crate::held_client) fn resolve_relative_module(file: &str, specifier: &str) -> String {
    let parent = Path::new(file).parent().unwrap_or_else(|| Path::new(""));
    let mut parts: Vec<&str> = parent
        .to_str()
        .unwrap_or_default()
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    for seg in specifier.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    strip_module_ext(&parts.join("/")).to_owned()
}

pub(super) fn import_target_file(file: &FileProjection, specifier: &str) -> Option<FileId> {
    file.imports
        .values()
        .find(|imp| imp.specifier == specifier)
        .and_then(|imp| imp.target_file)
}

pub(super) fn direct_imported_callee<'a>(
    file: &'a FileProjection,
    callee: &'a ArgExpr,
) -> Option<(&'a ImportBinding, &'a str)> {
    match callee {
        ArgExpr::Local { scope: 0, name } => {
            let import = file.imports.get(name)?;
            (import.kind != ImportKind::Namespace).then_some((import, import.imported.as_str()))
        }
        ArgExpr::Member(receiver, prop) => {
            let ArgExpr::Local { scope: 0, name } = receiver.as_ref() else {
                return None;
            };
            let import = file.imports.get(name)?;
            (import.kind == ImportKind::Namespace).then_some((import, prop.as_str()))
        }
        _ => None,
    }
}
