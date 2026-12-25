use crate::codebase::analysis_session::PathInterner;
use crate::codebase::lang_frontends::{LangFactMap, LangFileFacts};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn lang_file(path: &str, package: Option<&str>, module: Option<&str>) -> LangFileFacts {
    LangFileFacts {
        path: PathBuf::from(path),
        package: package.map(str::to_string),
        module: module.map(str::to_string),
        imports: vec!["dep".into()],
        declarations: vec!["Decl".into()],
        references: vec!["Decl".into()],
        mods: vec!["child".into()],
        ..LangFileFacts::default()
    }
}

fn facts_from(files: Vec<LangFileFacts>) -> LangFactMap {
    let mut facts = LangFactMap::default();
    for file in files {
        facts.index_file(file);
    }
    facts
}

#[test]
fn package_root_file_prefers_named_manifests_then_any_file() {
    let composer = BTreeSet::from([
        PathBuf::from("src/Service.php"),
        PathBuf::from("composer.json"),
    ]);
    assert_eq!(
        super::package_root_file(&composer).map(Path::as_os_str),
        Some(Path::new("composer.json").as_os_str())
    );

    let module = BTreeSet::from([
        PathBuf::from("src/lib/mod.rs"),
        PathBuf::from("src/util.rs"),
    ]);
    assert_eq!(
        super::package_root_file(&module).map(Path::as_os_str),
        Some(Path::new("src/lib/mod.rs").as_os_str())
    );

    let fallback = BTreeSet::from([PathBuf::from("src/util.rs")]);
    assert_eq!(
        super::package_root_file(&fallback).map(Path::as_os_str),
        Some(Path::new("src/util.rs").as_os_str())
    );
    assert!(super::package_root_file(&BTreeSet::new()).is_none());
}

#[test]
fn emit_helpers_cover_go_imports_mod_fallback_and_missing_packages() {
    let interner = PathInterner::new();
    let mut go = facts_from(vec![
        lang_file("/repo/a.go", Some("mod"), Some("a")),
        lang_file("/repo/dep.go", Some("mod"), Some("dep")),
    ]);
    go.files_by_module.insert(
        "dep".into(),
        BTreeSet::from([PathBuf::from("/repo/dep.go")]),
    );
    go.files
        .get_mut(&PathBuf::from("/repo/a.go"))
        .unwrap()
        .imports = vec!["dep".into()];
    let mut edges = Vec::new();
    super::emit_lang_edges(
        &go,
        super::EdgeKind::GoImport,
        super::EdgeKind::GoReference,
        &mut edges,
        &interner,
        None,
    );
    assert!(!edges.is_empty());

    let mut rust = facts_from(vec![
        lang_file("/repo/src/lib.rs", Some("crate"), None),
        lang_file("/repo/src/child.rs", Some("crate"), Some("child")),
    ]);
    edges.clear();
    super::emit_mod_edges(&rust, super::EdgeKind::RustMod, &mut edges, &interner);
    assert!(!edges.is_empty());

    rust.files_by_package
        .insert("empty".into(), BTreeSet::new());
    rust.package_path_deps
        .insert(("missing".into(), "crate".into()));
    rust.package_path_deps
        .insert(("empty".into(), "crate".into()));
    rust.package_path_deps
        .insert(("crate".into(), "missing".into()));
    rust.package_path_deps
        .insert(("crate".into(), "crate".into()));
    edges.clear();
    super::emit_package_edges(&rust, super::EdgeKind::RustPackage, &mut edges, &interner);
    super::emit_path_dep_package_edges(&rust, super::EdgeKind::RustPackage, &mut edges, &interner);
    assert!(edges
        .iter()
        .any(|(_, _, kind)| *kind == super::EdgeKind::RustPackage));
}

#[test]
fn lang_route_domain_helpers_cover_glob_aliases_and_handler_shapes() {
    let interner = PathInterner::new();
    let root = Path::new("/repo");
    let mut options = super::GraphConfigOptions::default();
    assert!(super::route_file_allowed(
        root,
        Path::new("/repo/routes/users.py"),
        &options
    ));

    let mut builder = globset::GlobSetBuilder::new();
    builder.add(globset::Glob::new("routes/**").unwrap());
    options.project_route_globset = Some(builder.build().unwrap());
    assert!(super::route_file_allowed(
        root,
        Path::new("/repo/routes/users.py"),
        &options
    ));
    assert!(!super::route_file_allowed(
        root,
        Path::new("/repo/models/users.py"),
        &options
    ));
    assert!(super::route_file_allowed(
        root,
        Path::new("routes/users.py"),
        &options
    ));

    let file = LangFileFacts {
        path: PathBuf::from("/repo/routes/users.py"),
        package: Some("app".into()),
        module: Some("routes.users".into()),
        imports: vec![
            "Views=controllers.views.UserView".into(),
            "plain".into(),
            "controllers.views".into(),
        ],
        declarations: vec!["UserView".into()],
        route_handlers: vec![
            ("/users".into(), "routes.users.UserView".into()),
            ("/alias".into(), "Views".into()),
            ("/rails".into(), "admin/users#index".into()),
            (
                "/php".into(),
                "App\\Http\\Controllers\\UserController::index".into(),
            ),
        ],
        ..LangFileFacts::default()
    };
    let other = LangFileFacts {
        path: PathBuf::from("/repo/controllers/views.py"),
        package: Some("app".into()),
        module: Some("controllers.views".into()),
        declarations: vec!["UserView".into()],
        ..LangFileFacts::default()
    };
    let foreign = LangFileFacts {
        path: PathBuf::from("/repo/other/views.py"),
        package: Some("other".into()),
        module: Some("controllers.views".into()),
        declarations: vec!["UserView".into()],
        ..LangFileFacts::default()
    };
    let mut facts = facts_from(vec![file.clone(), other.clone(), foreign.clone()]);
    facts.files_by_module.insert(
        "routes.users.UserView".into(),
        BTreeSet::from([file.path.clone(), other.path.clone()]),
    );
    facts
        .declarations
        .insert("UserView".into(), BTreeSet::from([other.path.clone()]));

    let mut edges = Vec::new();
    super::emit_route_edges(root, &facts, &options, &mut edges, &interner);
    assert!(edges
        .iter()
        .any(|(_, _, kind)| *kind == super::EdgeKind::RouteRef));

    assert_eq!(
        super::normalize_route_handler("'UsersView'.as_view()"),
        "UsersView"
    );
    assert_eq!(
        super::route_handler_names("admin/users#index"),
        vec!["Admin::UsersController".to_string()]
    );
    assert_eq!(
        super::route_handler_names("users#show"),
        vec!["UsersController".to_string()]
    );
    assert_eq!(
        super::route_handler_names("App\\Http\\UserController::index"),
        vec![
            "UserController".to_string(),
            "App\\Http\\UserController".to_string()
        ]
    );
    let dotted = super::route_handler_names("pkg.views.user_view");
    assert!(dotted.contains(&"user_view".to_string()));
    assert!(dotted.contains(&"pkg.views".to_string()));
    assert_eq!(super::snake_to_pascal("user_view"), "UserView");
    assert_eq!(super::snake_to_pascal("_hidden_"), "Hidden");

    assert!(super::handler_module_matches(
        "controllers.views.UserView",
        &other
    ));
    assert!(super::handler_module_matches("App::UsersController", &file));
    let no_module = LangFileFacts {
        module: None,
        ..file.clone()
    };
    assert!(super::handler_module_matches(
        "pkg.views.UserView",
        &no_module
    ));
    assert!(super::handler_module_matches(
        "routes.users.UserView",
        &file
    ));

    assert_eq!(
        super::remap_aliased_handler(&file, "Views.index"),
        "controllers.views.UserView.index"
    );
    assert_eq!(super::remap_aliased_handler(&file, "plain"), "plain");
    assert_eq!(
        super::aliased_route_names(&file, "Views".into()),
        vec![
            "Views".to_string(),
            "controllers.views.UserView".to_string(),
            "UserView".to_string()
        ]
    );

    assert!(dart_target_allowed(&file, &file, "UserView"));
    assert!(dart_target_allowed(&file, &other, "controllers.views"));
    assert!(dart_target_allowed(&file, &other, "App::UsersController"));
    assert_eq!(
        import_reaches_module("controllers.views", "controllers.views", "UserView"),
        (true, true)
    );
    assert_eq!(
        import_reaches_module("pkg/views", "other/views", "UserView"),
        (true, true)
    );

    let skipped = LangFileFacts {
        path: PathBuf::from("/repo/models/users.py"),
        route_handlers: vec![("/skip".into(), "models.users.View".into())],
        ..LangFileFacts::default()
    };
    facts.files.insert(skipped.path.clone(), skipped);
    edges.clear();
    super::emit_route_edges(root, &facts, &options, &mut edges, &interner);

    let none_pkg = LangFileFacts {
        path: PathBuf::from("/repo/routes/orphan.py"),
        package: None,
        module: Some("routes.orphan".into()),
        route_handlers: vec![("/orphan".into(), "App::Orphan".into())],
        ..LangFileFacts::default()
    };
    assert!(super::same_lang_package(&none_pkg, &file));
    assert!(super::handler_module_matches("App::Orphan", &none_pkg));
    assert!(super::handler_module_matches("admin/users#index", &file));
    assert!(!dart_target_allowed(
        &file,
        &LangFileFacts {
            path: PathBuf::from("/repo/other/unrelated.py"),
            package: Some("other".into()),
            module: Some("other.unrelated".into()),
            ..LangFileFacts::default()
        },
        "UserView"
    ));
    assert_eq!(
        super::route_handler_names("users#index"),
        vec!["UsersController".to_string()]
    );
}

/// Dart reference edges also accept a name found anywhere in the imports.
fn dart_target_allowed(file: &LangFileFacts, target: &LangFileFacts, reference: &str) -> bool {
    let facts = LangFactMap::default();
    super::reference_target_allowed(EdgeKind::DartReference, &facts, file, target, reference, (&[], &[]))
}

fn import_reaches_module(import: &str, module: &str, reference: &str) -> (bool, bool) {
    let file = LangFileFacts {
        imports: vec![import.into()],
        ..Default::default()
    };
    let reaches = super::ReferenceImports::new(&file).reaches(module, reference, true);
    let mut source = lang_file("source.rs", Some("source"), Some("source"));
    source.imports = file.imports;
    source.references = vec![reference.into()];
    let mut target = lang_file("target.rs", Some("target"), Some(module));
    target.declarations = vec![reference.into()];
    let mut edges = Vec::new();
    super::emit_lang_edges(
        &facts_from(vec![source, target]),
        EdgeKind::DartImport,
        EdgeKind::DartReference,
        &mut edges,
        &PathInterner::new(),
        None,
    );
    let emitted = edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::DartReference
            && from.as_file() == Some(Path::new("source.rs"))
            && to.as_file() == Some(Path::new("target.rs"))
    });
    (reaches, emitted)
}

#[test]
fn reference_imports_preserve_qualification_boundaries() {
    assert_eq!(
        import_reaches_module("a.b.c.d", "a.b", "other"),
        (true, true)
    );
    assert_eq!(
        import_reaches_module("a.bc.d", "a.b", "other"),
        (false, false)
    );
    assert_eq!(import_reaches_module("a/b/c", "a", "b/c"), (true, true));
    assert_eq!(import_reaches_module("a/b/c", "a", "c"), (false, false));
    assert_eq!(import_reaches_module("leaf", "other", "leaf"), (true, true));
    assert_eq!(import_reaches_module(".", "..", "leaf"), (true, true));
}

#[test]
fn rust_names_stay_in_their_package_and_go_names_follow_import_paths() {
    let source = |imports: &[&str]| LangFileFacts {
        imports: imports.iter().map(|import| import.to_string()).collect(),
        ..lang_file("a/src/run.rs", Some("a"), Some("run"))
    };
    let target = |path, package, module| lang_file(path, Some(package), Some(module));
    let allowed = |kind, facts: &LangFactMap, file: &LangFileFacts, to: &LangFileFacts| {
        super::reference_target_allowed(kind, facts, file, to, "config", (&[], &[]))
    };

    let rust = EdgeKind::RustUse;
    let file = source(&["config"]);
    let other = target("b/src/config.rs", "b", "config");
    // With no proven closure for `a`, the name still reaches another package.
    let mut facts = LangFactMap::default();
    assert!(allowed(rust, &facts, &file, &other));
    facts.crate_reach.insert("a".into(), Default::default());
    assert!(!allowed(rust, &facts, &file, &other));
    let declared = LangFileFacts {
        resolved_imports: vec![other.path.clone()],
        ..file.clone()
    };
    assert!(allowed(rust, &facts, &declared, &other));
    let sibling = target("a/src/config.rs", "a", "config");
    assert!(allowed(rust, &facts, &file, &sibling));
    // The word is imported, but the path does not lead to this module.
    let defaults = target("a/src/defaults.rs", "a", "defaults");
    assert!(!allowed(rust, &facts, &file, &defaults));
    // An unplaced name still leads into a connected package. The word alone does not.
    let dependency = target("b/src/defaults.rs", "b", "defaults");
    let reach = std::iter::once("b".to_string()).collect();
    facts.crate_reach.insert("a".into(), reach);
    assert!(allowed(rust, &facts, &file, &other));
    assert!(!allowed(rust, &facts, &file, &dependency));
    // Once this package has that module, the same name does not leave it.
    let mut placed = facts_from(vec![sibling]);
    placed
        .crate_reach
        .insert("a".into(), std::iter::once("b".to_string()).collect());
    assert!(!allowed(rust, &placed, &file, &other));
    let parent = LangFileFacts {
        declarations: vec!["Amount".into()],
        ..target("b/src/amount/mod.rs", "b", "amount")
    };
    let child = target("b/src/amount/total.rs", "b", "amount.total");
    let mut nested = facts_from(vec![parent.clone(), child.clone()]);
    nested
        .crate_reach
        .insert("a".into(), std::iter::once("b".to_string()).collect());
    let mut user = file.clone();
    user.named_imports = vec![parent.path.clone()];
    user.references = vec!["Amount".into()];
    // A child module is reached by an `impl` for a type the file imports.
    assert!(!allowed(rust, &nested, &user, &child));
    let members = nested.rust_members.entry(child.path.clone()).or_default();
    let types = members.impl_members.entry("config".into()).or_default();
    types.insert("Amount".into());
    // Cargo lets `a` use it, but this file names only the type: no call, no path.
    assert!(!allowed(rust, &nested, &user, &child));
    let written = nested.rust_members.entry(user.path.clone()).or_default();
    written.method_calls.insert("config".into());
    assert!(allowed(rust, &nested, &user, &child));
    assert!(allowed(rust, &nested, &user, &other));
    facts.unbound_files.insert(file.path.clone());
    assert!(allowed(rust, &facts, &file, &dependency));

    let go = EdgeKind::GoReference;
    let file = source(&["example.com/demo/orders/store"]);
    let short = target("store/store.go", "a", "store");
    let long = target("orders/store/store.go", "a", "orders/store");
    let users = target("users/store/store.go", "a", "users/store");
    let mut facts = facts_from(vec![short.clone(), long.clone(), users.clone()]);
    // With a `go.mod`, only the whole import path is a match.
    assert!(!allowed(go, &facts, &file, &long));
    // Known only by their folders, every module that ends the path is one.
    facts.suffix_modules = ["store", "orders/store", "users/store"]
        .map(String::from)
        .into();
    assert!(allowed(go, &facts, &file, &long));
    assert!(allowed(go, &facts, &file, &short));
    assert!(!allowed(go, &facts, &file, &users));
}

#[test]
#[cfg(feature = "test-instrumentation")]
fn reference_imports_visit_each_input_once_across_colliding_declarations() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("reference-imports"));
    let files = lang_files(&root);
    let store = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&files)));
    let facts =
        crate::codebase::lang_frontends::collect_rust_facts(&root, &files, &[".".into()], &store);
    let budget: usize = facts
        .files
        .values()
        .map(|file| file.imports.len() + file.path_modules.len())
        .sum();
    assert!(budget > 0);
    for name in ["plant", "water", "gather"] {
        assert_eq!(facts.declarations[name].len(), 2);
    }
    // Distinct kinds isolate references from explicit import edges.
    super::IMPORT_VISITS.set(0);
    let mut edges = Vec::new();
    super::emit_lang_edges(
        &facts,
        EdgeKind::RustMod,
        EdgeKind::RustUse,
        &mut edges,
        &PathInterner::new(),
        None,
    );
    assert_eq!(super::IMPORT_VISITS.get(), budget);
    let reference_count = |name: &str| {
        edges
            .iter()
            .filter(|(from, to, kind)| {
                *kind == EdgeKind::RustUse
                    && from
                        .as_file()
                        .is_some_and(|path| path.ends_with("caller.rs"))
                    && to.as_file().is_some_and(|path| path.ends_with(name))
            })
            .count()
    };
    assert_eq!(reference_count("grove.rs"), 1);
    assert_eq!(reference_count("meadow.rs"), 0);
}

#[test]
fn lowercase_path_targets_only_its_qualified_module() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("lowercase-paths"));
    let files = lang_files(&root);
    let store = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&files)));
    let facts =
        crate::codebase::lang_frontends::collect_rust_facts(&root, &files, &[".".into()], &store);
    let mut edges = Vec::new();
    super::emit_lang_edges(
        &facts,
        EdgeKind::RustMod,
        EdgeKind::RustUse,
        &mut edges,
        &PathInterner::new(),
        None,
    );
    let mut targets = edges
        .iter()
        .filter(|(from, _, kind)| {
            *kind == EdgeKind::RustUse
                && from
                    .as_file()
                    .is_some_and(|path| path.ends_with("harvest.rs"))
        })
        .map(|(_, to, _)| to.as_file().unwrap());
    assert_eq!(targets.next(), Some(root.join("src/amber.rs").as_path()));
    assert_eq!(targets.next(), None);
}
