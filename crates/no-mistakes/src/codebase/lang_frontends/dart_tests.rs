use super::directives::{parse, read, DartUri};
use super::packages::pubspec_name;
use super::{collect_dart_facts, extract_dart_imports};
use std::path::{Path, PathBuf};

fn dart_directives(source: &str) -> Vec<DartUri> {
    read(&parse(source), source).uris
}

#[test]
fn package_and_relative_imports_extract() {
    let path = Path::new("/app/lib/api.dart");
    let root = Path::new("/app");
    let source = r#"
import 'package:app/user.dart';
import './user.dart';
import 'dart:async';
export 'package:app/user.dart';
part 'extra.dart';
"#;
    let imports = extract_dart_imports(&dart_directives(source), path, Some(root), Some("app"));
    assert!(imports
        .iter()
        .any(|import| import == "package:app/user.dart"));
    assert!(imports
        .iter()
        .any(|import| import == "package:app/extra.dart"));
    assert!(!imports.iter().any(|import| import.starts_with("dart:")));
}

#[test]
fn raw_import_uris_extract() {
    let path = Path::new("/app/lib/api.dart");
    let root = Path::new("/app");
    let imports = extract_dart_imports(
        &dart_directives("import r'package:app/user.dart';\n"),
        path,
        Some(root),
        Some("app"),
    );
    assert_eq!(imports, vec!["package:app/user.dart"]);
}

#[test]
fn dart_collects_package_imports() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dart-flutter-http/fixture"),
    );
    let repo = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&repo)
        .into_iter()
        .map(|path| {
            let absolute = if path.is_absolute() {
                path
            } else {
                repo.join(path)
            };
            crate::codebase::ts_resolver::normalize_path(&absolute)
        })
        .filter(|path| path.starts_with(&root))
        .collect::<Vec<_>>();
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let facts = collect_dart_facts(&root, &files, &[".".into()], &store);
    let api = facts
        .files
        .values()
        .find(|file| file.path.ends_with("api.dart"))
        .expect("api");
    assert!(api
        .imports
        .iter()
        .any(|import| import == "package:app/user.dart"));
    assert_eq!(api.module.as_deref(), Some("package:app/api.dart"));
    assert!(facts
        .files
        .values()
        .all(|file| { file.queue_enqueues.is_empty() && file.queue_workers.is_empty() }));
}

#[test]
fn pubspec_name_is_the_top_level_one() {
    let name = |source| pubspec_name(source);
    assert_eq!(name("name: \"app\"\n").as_deref(), Some("app"));
    let commented = "name: app # mobile package\n";
    assert_eq!(name(commented).as_deref(), Some("app"));
    // This one names a plugin class.
    assert_eq!(name("flutter:\n  plugin:\n    name: Other\n"), None);
    assert_eq!(name("name: [\n"), None);
}

#[test]
fn extension_type_declarations_are_indexed() {
    let names = super::extract_named(
        "extension type UserId(int value) {}\nextension Foo on Bar {}",
        super::dart_decl_re(),
    );
    assert!(names.contains(&"UserId".to_string()));
    assert!(names.contains(&"Foo".to_string()));
}

#[test]
fn a_file_that_cannot_be_read_hides_what_it_imports() {
    let path = PathBuf::from("/app/lib/locked.dart");
    let mut facts = super::LangFactMap::default();
    facts.unread_files.insert(path.clone());
    super::libraries::link_libraries(&mut facts, Path::new("/app"), &[]);
    let gaps = facts.dart_libraries.gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].file, path);
    assert!(gaps[0].hides_dependency());
}

#[test]
fn a_pubspec_that_cannot_be_read_is_named_at_the_import() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/open-directives-dart/fixture"),
    );
    // The inventory has the last file, and it is gone when it is read.
    let files = [
        "no_pubspec/lib/no_pubspec.dart",
        "no_pubspec/pubspec.yaml",
        "legacy/lib/legacy.dart",
        "legacy/pubspec.yaml",
    ]
    .map(|file| root.join(file));
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let packages = ["no_pubspec".to_string(), "legacy".to_string()];
    let detail = |files: &[PathBuf]| {
        let facts = collect_dart_facts(&root, files, &packages, &store);
        let gaps = facts.dart_libraries.gaps();
        assert_eq!(gaps.len(), 1);
        gaps[0].detail.clone()
    };
    let unread = detail(&files);
    let expected = "in a package whose `pubspec.yaml` could not be read (";
    assert!(unread.contains(expected), "{unread}");
    assert!(!unread.contains(root.to_str().unwrap()), "{unread}");
    assert!(detail(&files[..3]).ends_with("in a package without a name"));
}
