use crate::codebase::lang_frontends::kafka::KafkaFile;
use crate::codebase::lang_frontends::{
    scan_kafka_file, scan_kafka_ts_fallback, topic_identity, LangFactMap, LangFileFacts,
    LangFrontendConfig, RustMembers,
};
include!("rust_symbol_edges.rs");
include!("php_edges.rs");
mod linked_imports;
include!("lock_imports.rs");
struct FrontendEdgeFlags<'a> {
    links: Option<&'a GraphFiles>,
    resources: &'a [PathBuf],
    ts_facts: Option<&'a dyn TsFactLookup>,
    symbols: bool,
    correspondence: bool,
    skip_rust: bool,
}

fn collect_language_frontend_edges(
    root: &Path,
    all_files: &Arc<Vec<PathBuf>>,
    config_options: Option<&GraphConfigOptions>,
    sources: &Arc<crate::codebase::ts_source::SourceStore>,
    interner: &PathInterner,
    session: &crate::codebase::analysis_session::AnalysisSession,
    flags: FrontendEdgeFlags<'_>,
) -> Vec<Edge> {
    let FrontendEdgeFlags {
        links,
        resources,
        ts_facts,
        symbols,
        correspondence,
        skip_rust,
    } = flags;
    let Some(options) = config_options else {
        return Vec::new();
    };
    let config = lang_config_from_options(options);
    if config_is_empty(&config)
        && options.queue_enqueues.is_empty()
        && options.queue_workers.is_empty()
    {
        return Vec::new();
    }
    let mut edges = Vec::new();
    if !config_is_empty(&config) {
        let facts = session.lang_frontend_facts(root, all_files, &config, sources);
        if let Some(links) = links {
            linked_imports::emit(links, &facts, &mut edges, interner);
        }
        emit_lock_imports(&facts, options, interner, &mut edges);
        let correspondence_facts = correspondence.then(|| facts.correspondence(sources));
        if !facts.python.template_users.is_empty() {
            for path in resources.iter().filter(|path| !path.extension().is_some_and(|ext| ext == "py")) {
                for user in path.ancestors().skip(1).filter_map(|dir| facts.python.template_users.get(dir)).flatten() {
                    push_file_edges(&mut edges, user, [path], EdgeKind::PythonReference, interner);
                }
            }
        }
        for (path, providers) in &facts.python.pytest {
            push_file_edges(&mut edges, path, providers, EdgeKind::PythonReference, interner);
        }
        emit_lang_edges(
            &facts.python,
            EdgeKind::PythonImport,
            EdgeKind::PythonReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        if correspondence {
            emit_python_source_edges(root, &facts.python, options, &mut edges, interner);
        }
        emit_lang_edges(
            &facts.go,
            EdgeKind::GoImport,
            EdgeKind::GoReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        crate::codebase::lang_frontends::go_interfaces::matches(&facts.go, |source, target| {
            if source != target {
                edges.push((
                    NodeId::file_in(interner, source),
                    NodeId::file_in(interner, target),
                    EdgeKind::GoImplements,
                ));
            }
        });
        emit_go_package_edges(&facts.go, &mut edges, interner);
        if !skip_rust {
            if symbols {
                emit_rust_symbol_edges(&facts.rust, &mut edges, interner);
            }
            emit_lang_edges(
                &facts.rust,
                EdgeKind::RustUse,
                EdgeKind::RustUse,
                &mut edges,
                interner,
                correspondence_facts,
            );
            emit_mod_edges(&facts.rust, EdgeKind::RustMod, &mut edges, interner);
            emit_package_edges(&facts.rust, EdgeKind::RustPackage, &mut edges, interner);
            emit_path_dep_package_edges(&facts.rust, EdgeKind::RustPackage, &mut edges, interner);
        }
        emit_lang_edges(
            &facts.ruby,
            EdgeKind::RubyRequire,
            EdgeKind::RubyReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        emit_php_edges(&facts, &mut edges, interner, correspondence_facts);
        emit_package_edges(&facts.php, EdgeKind::PhpPackage, &mut edges, interner);
        emit_lang_edges(
            &facts.java,
            EdgeKind::JavaImport,
            EdgeKind::JavaReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        emit_lang_edges(
            &facts.kotlin,
            EdgeKind::KotlinImport,
            EdgeKind::KotlinReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        emit_lang_edges(
            &facts.elixir,
            EdgeKind::ElixirImport,
            EdgeKind::ElixirReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        emit_lang_edges(
            &facts.dart,
            EdgeKind::DartImport,
            EdgeKind::DartReference,
            &mut edges,
            interner,
            correspondence_facts,
        );
        emit_queue_edges(root, &facts.python, options, &mut edges, interner);
        emit_queue_edges(root, &facts.go, options, &mut edges, interner);
        emit_queue_edges(root, &facts.ruby, options, &mut edges, interner);
        emit_queue_edges(root, &facts.php, options, &mut edges, interner);
        emit_route_edges(root, &facts.python, options, &mut edges, interner);
        emit_route_edges(root, &facts.go, options, &mut edges, interner);
        emit_route_edges(root, &facts.rust, options, &mut edges, interner);
        emit_route_edges(root, &facts.ruby, options, &mut edges, interner);
        emit_route_edges(root, &facts.php, options, &mut edges, interner);
        emit_route_edges(root, &facts.java, options, &mut edges, interner);
        emit_route_edges(root, &facts.kotlin, options, &mut edges, interner);
        emit_route_edges(root, &facts.elixir, options, &mut edges, interner);
    }
    if !options.queue_enqueues.is_empty() || !options.queue_workers.is_empty() {
        emit_kafka_edges(root, all_files.as_slice(), options, sources.as_ref(), ts_facts, &mut edges, interner);
    }
    edges
}

fn lang_config_from_options(options: &GraphConfigOptions) -> LangFrontendConfig {
    LangFrontendConfig {
        python_packages: options.python_packages.clone(),
        go_build: options.go_build.clone(),
        go_modules: options.go_modules.clone(),
        rust_packages: options.rust_packages.clone(),
        rails_apps: options.rails_apps.clone(),
        php_apps: options.php_apps.clone(),
        php_framework: options.php_framework.clone(),
        java_packages: options.java_packages.clone(),
        kotlin_packages: options.kotlin_packages.clone(),
        elixir_apps: options.elixir_apps.clone(),
        dart_packages: options.dart_packages.clone(),
    }
}

fn config_is_empty(config: &LangFrontendConfig) -> bool {
    config.python_packages.is_empty()
        && config.go_modules.is_empty()
        && config.rust_packages.is_empty()
        && config.rails_apps.is_empty()
        && config.php_apps.is_empty()
        && config.java_packages.is_empty()
        && config.kotlin_packages.is_empty()
        && config.elixir_apps.is_empty()
        && config.dart_packages.is_empty()
}
