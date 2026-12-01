use super::facts::LangFactMap;
use super::{
    collect_dart_facts, collect_elixir_facts, collect_go_facts, collect_java_facts,
    collect_kotlin_facts, collect_php_facts, collect_ruby_facts, collect_rust_facts,
};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

fn store(files: &[PathBuf]) -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(files)))
}

fn skipped(
    file: &str,
    collect: impl FnOnce(&std::path::Path, &[PathBuf], &[String], &SourceStore) -> LangFactMap,
) {
    let root = PathBuf::from("/nonexistent-no-mistakes-root");
    let files = vec![root.join(file)];
    let facts = collect(&root, &files, &["app".to_owned()], &store(&files));
    assert!(facts.files.is_empty(), "{file}: {:?}", facts.files);
}

#[test]
fn unreadable_files_are_skipped_by_every_frontend() {
    skipped("app/lib/a.dart", collect_dart_facts);
    skipped("app/lib/a.ex", collect_elixir_facts);
    skipped("app/a.go", collect_go_facts);
    skipped("app/A.java", collect_java_facts);
    skipped("app/A.kt", collect_kotlin_facts);
    skipped("app/a.rb", collect_ruby_facts);
    skipped("app/a.rs", collect_rust_facts);
    skipped("app/a.php", |root, files, apps, sources| {
        collect_php_facts(root, files, apps, None, sources)
    });
}
