use super::declaration_lines::named_declarations;
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_files_parallel, SourceLanguage};
use super::strip::strip_comments_keep_strings;
#[path = "python_imports.rs"]
mod imports;
use names::Names;
#[path = "python_http.rs"]
mod http;
#[path = "python_names.rs"]
mod names;
#[path = "python_roots.rs"]
mod roots;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_imports_tests.rs"]
mod tests;
use crate::codebase::test_discovery::python_layout::PythonLayout;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_python_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let files = files_under(all_files, &roots, "py");
    let layout = PythonLayout::new(root, sources);
    let fixtures = dashmap::DashMap::new();
    let language = SourceLanguage::Python;
    let parse_gaps = dashmap::DashMap::new();
    let bindings = dashmap::DashMap::new();
    let absolute = dashmap::DashSet::new();
    let mut facts = collect_files_parallel(files, language, sources, |path, source| {
        let tree = super::pytest::parse(path, source, sources, &parse_gaps);
        if let Some(parsed) =
            super::pytest::extract(path, source, sources, &layout, tree.as_deref())
        {
            fixtures.insert(path.to_owned(), parsed);
        }
        let (file, names, scope) =
            parse_python_file(root, path, &roots, packages, source, tree.as_deref());
        if let Some(scope) = scope {
            bindings.insert(path.to_owned(), scope);
        }
        for name in names.into_iter().filter(|name| name.contains('.')) {
            absolute.insert(name);
        }
        file
    });
    for (path, error) in sources.unread_sources(|_, unread| unread == language) {
        sources.record_python_error(&path, error);
    }
    let fixtures = fixtures.into_iter().collect();
    let super::pytest::Links {
        providers,
        unknown_users,
    } = super::pytest::link(&facts, &fixtures, sources, &layout);
    facts.pytest = providers;
    facts.template_users = super::pytest::templates::users(&fixtures, &roots);
    sources.record_unknown_fixture_users(unknown_users);
    let absolute = absolute.into_iter().collect();
    let bindings = bindings.into_iter().collect();
    let (modules, mut gaps) = roots::resolve(
        root, all_files, &roots, packages, &absolute, &bindings, &mut facts,
    );
    names::link(&mut facts, &bindings, &modules, &mut gaps);
    gaps.extend(std::collections::BTreeMap::from_iter(parse_gaps));
    sources.record_python_import_gaps(root, gaps);
    facts
}

fn parse_python_file(
    root: &Path,
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    source: &str,
    tree: Option<&ruff_python_ast::ModModule>,
) -> (LangFileFacts, Vec<String>, Option<Names>) {
    let text = strip_comments_keep_strings(source);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, packages);
    let package_root = package.as_ref().map(|name| {
        crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(name)))
    });
    let dir = package_root.as_deref();
    let mut scope = tree.map(|tree| Names::read(tree, path, package.as_deref(), dir, source));
    let module = imports::python_module(package.as_deref(), package_root.as_deref(), path);
    let (imports, absolute) = match &mut scope {
        Some(scope) => scope.imports(),
        None => imports::extract_python_imports(&text, path, package.as_deref(), dir),
    };
    let queue_enqueues = extract_celery_enqueues(&text, &imports);
    let queue_workers = extract_celery_workers(&text, module.as_deref());
    let declaration_lines = named_declarations(&symbols, python_decl_re());
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let route_handlers = http::extract_http_routes(&text);
    let file = LangFileFacts {
        path: path.to_path_buf(),
        package,
        module,
        imports,
        declarations,
        declaration_lines,
        references: extract_named(&symbols, python_ref_re()),
        routes: http::local_routes(&route_handlers, scope.as_mut()),
        route_handlers,
        http_calls: super::http_clients::extract_python(&text, &symbols),
        http_call_facts: Vec::new(),
        queue_enqueues,
        queue_workers,
        mods: Vec::new(),
        ..Default::default()
    };
    (file, absolute, scope)
}

fn extract_celery_workers(source: &str, module: Option<&str>) -> Vec<String> {
    let mut names = extract_named(source, celery_named_task_re());
    for name in extract_named(source, celery_fn_task_re()) {
        names.push(match module {
            Some(module) => format!("{module}.{name}"),
            None => name,
        });
    }
    names.sort();
    names.dedup();
    names
}

fn extract_celery_enqueues(source: &str, imports: &[String]) -> Vec<String> {
    let mut names = extract_named(source, celery_enqueue_re());
    let extras: Vec<String> = names
        .iter()
        .flat_map(|name| {
            imports.iter().filter_map(move |import| {
                let target = import
                    .split_once('=')
                    .map(|(_, target)| target)
                    .unwrap_or(import);
                if target == name || target.ends_with(&format!(".{name}")) {
                    Some(target.to_string())
                } else {
                    None
                }
            })
        })
        .collect();
    names.extend(extras);
    names.sort();
    names.dedup();
    names
}

fn extract_named(source: &str, re: &Regex) -> Vec<String> {
    let mut values: Vec<String> = re
        .captures_iter(source)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string()))
        .collect();
    values.sort();
    values.dedup();
    values
}

fn python_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:async\s+)?(?:def|class)\s+([A-Za-z_]\w*)").expect("decl")
    })
}

fn python_ref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]+)\b").expect("ref"))
}

fn celery_enqueue_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Za-z_]\w*)\.(?:delay|apply_async)\s*\(").expect("enqueue"))
}

fn celery_named_task_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"@(?:shared_task|[\w.]+\.task)\([^)]*name\s*=\s*["']([^"']+)["']"#)
            .expect("named")
    })
}

fn celery_fn_task_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)@(?:shared_task|[\w.]+\.task)(?:\([^)]*\))?\s*\n\s*(?:async\s+)?def\s+([A-Za-z_]\w*)")
            .expect("fn task")
    })
}
