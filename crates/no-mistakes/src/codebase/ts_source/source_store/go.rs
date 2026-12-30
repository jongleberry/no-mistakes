use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tree_sitter::Tree;

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Option<Tree>>>>;
pub(super) type NativeDynamoSlots = DashMap<PathBuf, Arc<OnceLock<Arc<dyn Any + Send + Sync>>>>;

impl SourceStore {
    #[doc(hidden)]
    pub fn cached_native_dynamo<T: Send + Sync + 'static>(
        &self,
        path: &Path,
        init: impl FnOnce() -> T,
    ) -> Arc<T> {
        let slot = once_lock_slot(
            self.native_dynamo.get_or_init(DashMap::new),
            path.to_path_buf(),
        );
        let value = slot.get_or_init(|| Arc::new(init()));
        Arc::clone(value)
            .downcast::<T>()
            .expect("native_dynamo slot type mismatch")
    }

    pub fn go_tree(&self, path: &Path, source: &str) -> Option<Tree> {
        let slot = once_lock_slot(self.go.get_or_init(DashMap::new), path.to_path_buf());
        slot.get_or_init(|| {
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(&tree_sitter_go::LANGUAGE.into()).ok()?;
            parser.parse(source, None)
        })
        .clone()
    }
}

impl SourceStore {
    pub fn existing_queue_tree(&self, path: &Path) -> Option<Tree> {
        self.queue.get()?.get(path)?.get()?.clone()
    }

    pub fn queue_tree(&self, path: &Path, source: &str) -> Option<Tree> {
        let language = match path.extension()?.to_str()? {
            "go" => return self.go_tree(path, source),
            "rs" => tree_sitter_rust::LANGUAGE,
            "java" => tree_sitter_java::LANGUAGE,
            "kt" | "kts" => tree_sitter_kotlin_ng::LANGUAGE,
            "rb" => tree_sitter_ruby::LANGUAGE,
            "php" => tree_sitter_php::LANGUAGE_PHP,
            _ => return None,
        };
        let slot = once_lock_slot(self.queue.get_or_init(DashMap::new), path.to_path_buf());
        slot.get_or_init(|| {
            #[cfg(any(test, feature = "test-support"))]
            crate::ast::record_parse_path(path);
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(&language.into()).ok()?;
            parser.parse(source, None)
        })
        .clone()
    }
}

#[cfg(test)]
mod test_support;
