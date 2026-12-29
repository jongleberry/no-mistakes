use super::{imported, trace, CheckFileFacts, FileIdMap, Path, PathBuf};
use crate::codebase::postgres::sql_identifier_syntax::Input;

pub(in super::super) fn project(
    support: &mut crate::codebase::postgres_analysis::LiteralSupport<'_>,
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let mut selected = Vec::new();
    for (path, file) in &*files {
        let syntax = &file.postgres().sql_identifier_syntax;
        for (index, local, call) in &syntax.named_calls {
            let Some((source, name)) = imported(file, local) else {
                continue;
            };
            let profile = &syntax.profiles[*index].0;
            if source == profile.import_specifier {
                continue;
            }
            let Some(target) = resolve(source, path) else {
                continue;
            };
            let evidence = trace(files, profile, resolve, target, name, Some(support));
            if evidence.configured {
                let mut call = call.clone();
                if evidence.other {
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
