use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tree_sitter::Tree;

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Option<Tree>>>>;

use no_mistakes_dynamodb_engine::facts::{DynamoFileFacts, DynamoLanguage};
pub(super) type DynamoSlots = DashMap<PathBuf, Arc<OnceLock<DynamoFileFacts>>>;

impl SourceStore {
    pub(crate) fn native_dynamo(
        &self,
        language: DynamoLanguage,
        path: &Path,
        rel: &str,
        source: &str,
    ) -> no_mistakes_dynamodb_engine::facts::DynamoFileFacts {
        if language != DynamoLanguage::Go {
            let slot = once_lock_slot(
                self.native_dynamo.get_or_init(DashMap::new),
                path.to_path_buf(),
            );
            return slot
                .get_or_init(|| no_mistakes_dynamodb_engine::native::extract(language, rel, source))
                .clone();
        }
        let tree = self.go_tree(path, source);
        no_mistakes_dynamodb_engine::go::extract(rel, source, tree.as_ref().map(Tree::root_node))
    }

    pub fn go_tree(&self, path: &Path, source: &str) -> Option<Tree> {
        let slot = once_lock_slot(self.go.get_or_init(DashMap::new), path.to_path_buf());
        slot.get_or_init(|| no_mistakes_dynamodb_engine::go::syntax::parse(source))
            .clone()
    }
}

impl SourceStore {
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
            let mut parser = tree_sitter::Parser::new();
            parser.set_language(&language.into()).ok()?;
            parser.parse(source, None)
        })
        .clone()
    }
}
