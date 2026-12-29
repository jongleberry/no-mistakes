use super::{FileInput, SourceStore};
use crate::codebase::ts_resources::module_text_reads;
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(in crate::codebase::postgres::check_analysis::file) struct FileQueries {
    pub reads: HashMap<u32, Arc<str>>,
    pub bindings: Vec<((u32, u32), Arc<str>)>,
}

/// Read only inventoried sibling SQL files through the same store as the
/// importing module. Any failed proof leaves the executor unresolved.
pub(in crate::codebase::postgres::check_analysis::file) fn collect(
    sources: Option<&SourceStore>,
    input: FileInput<'_, '_>,
) -> FileQueries {
    let mut queries = FileQueries::default();
    let Some(sources) =
        sources.filter(|_| input.plan.embedded_sql || !input.plan.embedded_sql_options.is_empty())
    else {
        return queries;
    };
    module_text_reads(input.program, |start, binding, relative| {
        let Some(name) = relative.strip_prefix("./") else {
            return;
        };
        if !name.ends_with(".sql") || name.contains(['/', '\\', ':']) {
            return;
        }
        let path = input.path.with_file_name(name);
        let Some(kind) = sources.inventory().classification_for_path(&path) else {
            return;
        };
        if !kind.is_lexical_file() || !sources.workflow_in_root(input.root, &path).unwrap_or(false)
        {
            return;
        }
        // An unreadable constant keeps the existing unresolved-input diagnostic
        // at every configured executor, including the lock inventory baseline.
        // ast-grep-ignore: no-discarded-source-read
        if let Ok(sql) = sources.read_path(&path) {
            if input.plan.query_annotation_heads {
                queries.bindings.push((binding, Arc::clone(&sql)));
            }
            queries.reads.insert(start, sql);
        }
    });
    queries
}
