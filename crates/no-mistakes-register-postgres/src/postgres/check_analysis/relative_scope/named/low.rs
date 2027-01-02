use super::{imported, trace, CheckFileFacts, FileIdMap, Path, PathBuf};
use crate::postgres::sql_identifier_syntax::Input;
use crate::CheckFileFactsPostgresExt as _;

pub(in super::super) fn project(
    support: &mut no_mistakes_core::codebase::postgres_analysis::LiteralSupport<'_>,
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    // Only completed traces are reusable. Each traversal owns its cycle guard.
    let mut traces = super::FxHashMap::default();
    let mut selected = Vec::new();
    for (path, file) in &*files {
        let mut origins = super::FxHashMap::default();
        let syntax = &file.postgres().sql_identifier_syntax;
        for (index, local, call) in &syntax.named_calls {
            let profile = &syntax.profiles[*index].0;
            let module = profile.import_specifier.as_str();
            let evidence = origins.entry((module, local.as_str())).or_insert_with(|| {
                let (source, name) = imported(file, local)?;
                if source == module {
                    return None;
                }
                let target = resolve(source, path)?;
                let key = (module, target, name);
                Some(
                    traces
                        .entry(key)
                        .or_insert_with_key(|(_, target, _)| {
                            trace(files, module, resolve, target.clone(), name, Some(support))
                        })
                        .clone(),
                )
            });
            let Some(evidence) = evidence else { continue };
            if let Some(ambiguous) = evidence.ambiguity(profile) {
                let mut call = call.clone();
                if ambiguous {
                    call.input = Input::Unknown;
                }
                selected.push((path.to_owned(), *index, call));
            }
        }
    }
    for (path, index, call) in selected {
        let syntax = &mut files
            .get_mut(&path)
            .unwrap()
            .postgres_mut()
            .sql_identifier_syntax;
        let calls = &mut syntax.profiles[index].1;
        if let Err(slot) = calls.binary_search_by_key(&call.span, |c| c.span) {
            calls.insert(slot, call);
        }
    }
}

#[cfg(test)]
mod tests;
