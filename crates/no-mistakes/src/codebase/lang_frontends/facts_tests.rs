use super::facts::LangFactMap;
use super::{
    collect_dart_facts, collect_elixir_facts, collect_go_facts, collect_java_facts,
    collect_kotlin_facts, collect_php_facts, collect_python_facts, collect_ruby_facts,
    collect_rust_facts,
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
    let sources = store(&files);
    let facts = collect(&root, &files, &["app".to_owned()], &sources);
    assert!(facts.files.is_empty(), "{file}: {:?}", facts.files);
    assert_eq!(facts.unread_files, files.iter().cloned().collect());
    let recorded = sources.unread_sources(|_, _| true);
    assert!(recorded.keys().eq(&files), "{file}: {recorded:?}");
}

#[test]
fn unreadable_files_are_skipped_by_every_frontend() {
    skipped("app/lib/a.dart", collect_dart_facts);
    skipped("app/lib/a.ex", collect_elixir_facts);
    skipped("app/a.go", collect_go_facts);
    skipped("app/A.java", collect_java_facts);
    skipped("app/A.kt", collect_kotlin_facts);
    skipped("app/a.py", collect_python_facts);
    skipped("app/a.rb", collect_ruby_facts);
    skipped("app/a.rs", collect_rust_facts);
    skipped("app/a.php", |root, files, apps, sources| {
        collect_php_facts(root, files, apps, None, sources)
    });
}

fn saved(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name),
    );
    let files = super::test_support::all_files(&root);
    (root, files)
}

#[test]
fn a_latin1_go_mod_still_names_its_module() {
    let (root, files) = saved("rejected-sources/fixture/go");
    let facts = collect_go_facts(&root, &files, &[".".to_owned()], &store(&files));
    let money = &facts.files[&root.join("money/money.go")];
    assert_eq!(money.module.as_deref(), Some("example.com/shop/money"));
    let latin1 = root.join("latin1/latin1_test.go");
    assert!(facts.unread_files.iter().eq([&latin1]));
}

#[test]
fn a_pubspec_that_dart_rejects_is_unread() {
    let (root, files) = saved("rejected-sources/fixture/dart");
    let facts = collect_dart_facts(&root, &files, &[".".to_owned()], &store(&files));
    assert_eq!(facts.files.len(), 2);
    assert!(facts.unread_files.iter().eq([&root.join("pubspec.yaml")]));
}

#[test]
fn a_missing_manifest_is_not_unread() {
    let (root, files) = saved("rejected-sources/fixture/dart/lib");
    let sources = store(&files);
    let packages = [".".to_owned()];
    assert!(collect_dart_facts(&root, &files, &packages, &sources)
        .unread_files
        .is_empty());
    collect_go_facts(&root, &files, &packages, &sources);
    collect_rust_facts(&root, &files, &packages, &sources);
    assert!(sources.unread_sources(|_, _| true).is_empty());
}

#[test]
fn manifests_that_cannot_be_decoded_are_unread() {
    let (root, files) = saved("rejected-manifests/fixture");
    let sources = store(&files);
    let packages = [".".to_owned()];
    let go = collect_go_facts(&root, &files, &packages, &sources);
    assert!(go.files.contains_key(&root.join("money.go")));
    assert!(go.unread_files.iter().eq([&root.join("go.mod")]));
    let rust = collect_rust_facts(&root, &files, &packages, &sources);
    assert!(rust.files.contains_key(&root.join("src/lib.rs")));
    assert!(rust.unread_files.iter().eq([&root.join("Cargo.toml")]));
    let recorded = sources.unread_sources(|_, _| true);
    assert!(recorded
        .keys()
        .eq([&root.join("Cargo.toml"), &root.join("go.mod")]));
}

#[test]
fn a_go_mod_above_the_listed_folder_that_cannot_be_decoded_is_unread() {
    let (root, files) = saved("rejected-manifests/fixture");
    let sources = store(&files);
    let facts = collect_go_facts(&root, &files, &["price".to_owned()], &sources);
    let price = &facts.files[&root.join("price/price.go")];
    assert_eq!(price.module.as_deref(), Some("price"));
    assert!(facts.unread_files.iter().eq([&root.join("go.mod")]));
    assert!(sources
        .unread_sources(|_, _| true)
        .keys()
        .eq([&root.join("go.mod")]));
}
