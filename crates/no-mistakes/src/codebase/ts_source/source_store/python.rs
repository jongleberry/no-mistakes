use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use ruff_python_ast::ModModule;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Option<Arc<ModModule>>>>>;

impl SourceStore {
    pub(crate) fn python_dynamo(
        &self,
        path: &Path,
        rel: &str,
        source: &str,
    ) -> no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
        let module = self.python_module(path, source);
        no_mistakes_dynamodb_engine::python::extract(rel, source, module.as_deref())
    }

    pub(crate) fn python_module(&self, path: &Path, source: &str) -> Option<Arc<ModModule>> {
        let slot = once_lock_slot(self.python.get_or_init(DashMap::new), path.to_path_buf());
        slot.get_or_init(|| {
            no_mistakes_dynamodb_engine::python::syntax::parse(source).map(Arc::new)
        })
        .clone()
    }
}
