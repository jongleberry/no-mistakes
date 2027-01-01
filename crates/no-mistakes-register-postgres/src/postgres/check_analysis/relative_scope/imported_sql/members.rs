//! Reuse the prepared import projection. A missing link leaves an opaque occurrence.
use super::{CheckFileFacts, FileIdMap, Locator, Path, PathBuf, Shared};
use crate::CheckFileFactsPostgresExt as _;

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) {
    let bindings = super::locate::BindingFiles(files);
    let mut shared = Shared::new(files, Locator::new(&bindings, resolve));
    let mut updates = Vec::new();
    for (path, file) in &*files {
        let syntax = &file.postgres().sql_identifier_syntax;
        if syntax.member_imports.is_empty() {
            continue;
        }
        let mut resolved = Vec::new();
        for (index, name) in &syntax.member_imports {
            let Some((origin, local)) = shared.find(path, name, None) else {
                continue;
            };
            if origin == *path {
                continue;
            }
            if let Some(text) = files.get(&origin).and_then(|file| {
                file.postgres()
                    .sql_identifier_syntax
                    .member_literals
                    .get(&local)
            }) {
                resolved.push((*index, text.clone()));
            }
        }
        updates.push((path.clone(), resolved));
    }
    for (path, resolved) in updates {
        let syntax = &mut files
            .get_mut(&path)
            .unwrap()
            .postgres_mut()
            .sql_identifier_syntax;
        for (index, text) in resolved {
            syntax.ratchet_members[index].2 = Some(text);
        }
        syntax.ratchet_members.retain(|(_, _, text)| {
            text.as_deref()
                .is_none_or(crate::postgres::embedded::baseline_statement)
        });
        syntax.member_imports.clear();
    }
}
