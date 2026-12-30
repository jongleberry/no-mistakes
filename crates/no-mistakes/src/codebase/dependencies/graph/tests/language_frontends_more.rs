#[test]
fn language_frontend_edges_keep_go_imports_across_modules() {
    let go = lang_fixture("go-asynq");
    let mut options = lang_options();
    options.go_modules = vec!["worker".into(), "nested".into()];
    let go_edges = collect_language_frontend_edges_for_test(&go, &lang_files(&go), Some(&options));
    assert!(go_edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::GoImport
            && from
                .as_file()
                .is_some_and(|path| path.ends_with("enqueue.go"))
            && to
                .as_file()
                .is_some_and(|path| path.ends_with("nested/mail.go"))
    }));
}

fn matches_any_naive(rel: &Path, globs: &[String]) -> bool {
    globs.iter().any(|glob| {
        globset::Glob::new(glob)
            .ok()
            .is_some_and(|compiled| compiled.compile_matcher().is_match(rel))
    })
}

#[test]
fn compiled_queue_globs_agree_with_per_file_glob_new() {
    let kafka = lang_fixture("kafka-topics");
    let files = lang_files(&kafka);
    // "[" is an invalid glob; compile_queue_globs must ignore it like Glob::new.
    let globs = vec!["**/*".into(), "[".into(), "producer.ts".into()];
    let compiled = compile_queue_globs(&globs);
    for path in &files {
        let rel = path.strip_prefix(&kafka).unwrap_or(path);
        let naive = matches_any_naive(rel, &globs);
        let compiled_hit = compiled
            .matchers
            .iter()
            .any(|(matcher, _)| matcher.is_match(rel));
        assert_eq!(
            naive,
            compiled_hit,
            "compiled glob match must agree with Glob::new per file for {}",
            path.display()
        );
    }
}

#[test]
fn empty_language_config_still_emits_kafka_queue_edges() {
    let kafka = lang_fixture("kafka-topics");
    let options = GraphConfigOptions {
        queue_enqueues: vec!["**/*".into()],
        queue_workers: vec!["**/*".into()],
        queue_cluster: Some("orders".into()),
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&kafka, &lang_files(&kafka), Some(&options));
    assert!(edges
        .iter()
        .any(|(_, _, kind)| *kind == EdgeKind::QueueEnqueue));
}

#[test]
fn configured_kafka_glob_matches_a_java_producer_without_language_queue_facts() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-kafka-java"),
    );
    let options = GraphConfigOptions {
        queue_enqueues: vec!["**/*.java".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, _, kind)| {
        *kind == EdgeKind::QueueEnqueue
            && from.as_file().is_some_and(|path| path.ends_with("Publisher.java"))
    }));
}

#[test]
fn rust_path_deps_emit_package_and_mod_edges() {
    let root = lang_fixture("rust-path-deps");
    let options = GraphConfigOptions {
        rust_packages: vec!["app".into(), "helper".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::RustMod
            && from.as_file().is_some_and(|path| path.ends_with("app/src/lib.rs"))
            && to.as_file().is_some_and(|path| path.ends_with("app/src/alt.rs"))
    }));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::RustPackage
            && from.as_file().is_some_and(|path| path.ends_with("app/src/lib.rs"))
            && to
                .as_file()
                .is_some_and(|path| path.ends_with("helper/src/lib.rs"))
    }));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::RustPackage
            && from.as_file().is_some_and(|path| path.ends_with("app/src/lib.rs"))
            && to
                .as_file()
                .is_some_and(|path| path.ends_with("tests/integration.rs"))
    }));
}

#[test]
fn rails_sidekiq_emits_queue_enqueue_and_worker_edges() {
    let root = lang_fixture("rails-sidekiq");
    let edges =
        collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&lang_options()));
    assert!(edges.iter().any(|(from, _, kind)| {
        *kind == EdgeKind::QueueEnqueue
            && from
                .as_file()
                .is_some_and(|path| path.ends_with("users_controller.rb"))
    }));
    assert!(edges.iter().any(|(_, to, kind)| {
        *kind == EdgeKind::QueueWorker
            && to.as_file().is_some_and(|path| path.ends_with("mail_worker.rb"))
    }));
    assert!(edges.iter().all(|(from, _, kind)| {
        *kind != EdgeKind::QueueEnqueue
            || from
                .as_file()
                .is_none_or(|path| !path.ends_with("dynamic.rb"))
    }));
}

#[test]
fn dart_exact_imports_cross_configured_packages() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dart-cross-package/fixture"),
    );
    let options = GraphConfigOptions {
        dart_packages: vec!["libs/shared".into(), "services/app".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::DartImport
            && from.as_file().is_some_and(|path| path.ends_with("app.dart"))
            && to.as_file().is_some_and(|path| path.ends_with("user.dart"))
    }));
}

#[test]
fn dart_http_calls_match_configured_ts_backend_routes() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dart-flutter-http/fixture"),
    );
    let options = super::graph_config_options(&root).expect("dart fixture config");
    let files = lang_files(&root);
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let edges = super::collect_http_call_edges(
        &root,
        None,
        &[],
        &files,
        &files,
        Some(&options),
        &store,
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::HttpCall
            && from.as_file().is_some_and(|path| path.ends_with("api.dart"))
            && to.as_file().is_some_and(|path| path.ends_with("server.ts"))
    }));
    assert!(edges.iter().all(|(_, to, kind)| {
        *kind != EdgeKind::HttpCall
            || to.as_file().is_none_or(|path| !path.ends_with("admin.ts"))
    }));
}

#[test]
fn lang_route_helpers_cover_alias_controller_and_module_views() {
    let file = crate::codebase::lang_frontends::LangFileFacts {
        path: PathBuf::from("/app/users.rb"),
        package: Some("app".into()),
        module: Some("Users".into()),
        imports: vec!["Users=Admin.Users".into(), "mail".into()],
        ..Default::default()
    };
    let other = crate::codebase::lang_frontends::LangFileFacts {
        path: PathBuf::from("/app/admin.rb"),
        package: Some("app".into()),
        module: Some("Admin.Users".into()),
        ..Default::default()
    };
    assert_eq!(
        route_handler_names("users#index"),
        vec!["UsersController".to_string()]
    );
    assert_eq!(
        route_handler_names("Admin::UsersController::show"),
        vec!["Admin".to_string(), "Admin".to_string()]
    );
    assert!(route_handler_names("Users.as_view()").contains(&"Users".to_string()));
    assert_eq!(
        rails_controller_names("admin/users"),
        vec!["Admin::UsersController".to_string()]
    );
    assert_eq!(snake_to_pascal("user_mailer"), "UserMailer");
    assert!(handler_module_matches("Admin.Users.index", &other));
    let nested = crate::codebase::lang_frontends::LangFileFacts {
        path: PathBuf::from("/app/nested.rb"),
        package: Some("app".into()),
        module: Some("pkg.Admin".into()),
        ..Default::default()
    };
    assert!(handler_module_matches("Admin.Users", &nested));
    assert!(aliased_route_names(&file, "Users".into()).contains(&"Admin.Users".to_string()));
    assert_eq!(
        remap_aliased_handler(&file, "Users.index"),
        "Admin.Users.index"
    );
    assert!(ruby_target_allowed(&file, &other, "Admin::Users"));
    assert_eq!(
        import_reaches_module("Admin.Users", "Admin.Users", "index"),
        (true, true)
    );
    assert!(route_file_allowed(
        Path::new("/repo"),
        Path::new("/repo/app/users.rb"),
        &GraphConfigOptions::default()
    ));
}

#[test]
fn java_exact_imports_cross_configured_packages() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/java-cross-package/fixture"),
    );
    let options = GraphConfigOptions {
        java_packages: vec!["libs/shared".into(), "services/app".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::JavaImport
            && from
                .as_file()
                .is_some_and(|path| path.ends_with("App.java"))
            && to.as_file().is_some_and(|path| path.ends_with("User.java"))
    }));
}

#[test]
fn kotlin_exact_imports_cross_configured_packages() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/kotlin-cross-package/fixture"),
    );
    let options = GraphConfigOptions {
        kotlin_packages: vec!["libs/shared".into(), "services/app".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::KotlinImport
            && from.as_file().is_some_and(|path| path.ends_with("App.kt"))
            && to.as_file().is_some_and(|path| path.ends_with("User.kt"))
    }));
}

#[test]
fn elixir_exact_imports_cross_configured_packages() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/elixir-cross-package/fixture"),
    );
    let options = GraphConfigOptions {
        elixir_apps: vec!["libs/shared".into(), "services/app".into()],
        ..GraphConfigOptions::default()
    };
    let edges = collect_language_frontend_edges_for_test(&root, &lang_files(&root), Some(&options));
    assert!(edges.iter().any(|(from, to, kind)| {
        *kind == EdgeKind::ElixirImport
            && from.as_file().is_some_and(|path| path.ends_with("run.ex"))
            && to.as_file().is_some_and(|path| path.ends_with("user.ex"))
    }));
}

#[test]
fn java_reference_projection_keeps_references_without_emitting_imports() {
    let mut caller = lang_file("/repo/Caller.java", Some("app"), None);
    caller.declarations.clear();
    let mut target = lang_file("/repo/Decl.java", Some("app"), Some("dep"));
    target.references.clear();
    caller.resolved_imports.push(target.path.clone());
    let facts = facts_from(vec![caller, target]);
    let interner = PathInterner::new();
    let mut full = Vec::new();
    super::emit_lang_edges(
        &facts,
        EdgeKind::JavaImport,
        EdgeKind::JavaReference,
        &mut full,
        &interner,
        None,
    );
    assert!(full.iter().any(|edge| edge.2 == EdgeKind::JavaImport));
    full.retain(|edge| edge.2 == EdgeKind::JavaReference);
    assert_eq!(full.len(), 1);

    let mut selected = Vec::new();
    super::emit_selected_lang_edges(
        &facts,
        None,
        EdgeKind::JavaReference,
        &mut selected,
        &interner,
        Some(&crate::codebase::lang_frontends::CorrespondenceFacts::default()),
    );
    assert_eq!(selected, full);
}

#[test]
fn linked_sources_bounds_java_work() {
    use crate::diagnostics::{with_observer, InvocationObserver};

    // Each caller imports dep and sees two other declarations of Decl
    // that require a namespace check. None has a parsed subject.
    let mut dep = lang_file("/repo/Decl.java", Some("app"), Some("dep"));
    dep.imports.clear();
    dep.references.clear();
    let target = dep.path.clone();
    let facts = facts_from(vec![
        lang_file("/repo/A.java", Some("app"), Some("a")),
        lang_file("/repo/B.java", Some("app"), Some("b")),
        lang_file("/repo/C.java", Some("app"), Some("c")),
        dep,
    ]);
    let query = super::ReferenceFacts::Lang(&facts, EdgeKind::JavaImport, EdgeKind::JavaReference);
    let symbols = crate::codebase::lang_frontends::CorrespondenceFacts::default();
    let observer = InvocationObserver::new(true);
    let linked = with_observer(Some(observer.clone()), || {
        query.linked_sources_map(&Default::default(), Some(&symbols))
    });
    assert_eq!(linked[&target].len(), 3);
    let work = observer.snapshot().work;
    assert_eq!(work.get("graph.java_import_edges").copied().unwrap_or(0), 0);
    // One qualified-name scan plus one namespace probe per subjectless source.
    assert_eq!(work["graph.subject_lookups"], 2 * facts.files.len() as u64);

    // The full graph must exercise the import counter on the same input.
    let full = InvocationObserver::new(true);
    with_observer(Some(full.clone()), || query.reverse_adjacency());
    assert_eq!(full.snapshot().work["graph.java_import_edges"], 3);
}
