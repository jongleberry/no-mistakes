use crate::fx::{FxHashMap, FxHashSet};
use crate::query_annotation::evaluate::File;
use crate::query_annotation::module_ids::ModuleIds;
use crate::query_annotation::modules::Module;
use crate::query_annotation::QueryAnnotationFileFacts;
use no_mistakes_ts_facts::extract::ImportFacts as TsFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn empty_files<'a>(
    paths: &[PathBuf],
    facts: &'a QueryAnnotationFileFacts,
) -> (Arc<ModuleIds>, FxHashMap<PathBuf, File<'a>>) {
    let ids = Arc::new(ModuleIds::new(paths.iter().cloned()));
    let module =
        Arc::new(Module::new(Arc::new(TsFileFacts::default())).with_module_ids(Arc::clone(&ids)));
    let mut files = FxHashMap::default();
    for path in paths {
        files.insert(
            path.clone(),
            File {
                facts,
                module: Arc::clone(&module),
                executors: FxHashSet::default(),
            },
        );
    }
    (ids, files)
}
