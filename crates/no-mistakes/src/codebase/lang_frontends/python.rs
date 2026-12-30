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
pub(super) use names::single_assignments;
#[path = "python_reads.rs"]
mod reads;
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

/// Walk from the resolved module toward its import root, excluding the
/// module itself when it is a package.
pub(crate) fn package_initializers<'a>(
    target: &'a Path,
    name: &str,
) -> impl Iterator<Item = PathBuf> + 'a {
    let skip = 1 + usize::from(target.ends_with("__init__.py"));
    target
        .ancestors()
        .skip(skip)
        .take(name.matches(['.', '/', '\\']).count())
        .map(|dir| dir.join("__init__.py"))
}

pub(crate) fn collect_python_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let files = files_under(all_files, &roots, "py");
    let layout = PythonLayout::new(root, sources);
    let clients = dashmap::DashMap::new();
    let urls = dashmap::DashMap::new();
    let fixtures = dashmap::DashMap::new();
    let language = SourceLanguage::Python;
    let parse_gaps = dashmap::DashMap::new();
    let bindings = dashmap::DashMap::new();
    let absolute = dashmap::DashSet::new();
    let mut facts = collect_files_parallel(files, language, sources, |path, source| {
        let tree = super::pytest::parse(path, source, sources, &parse_gaps);
        let mut parsed = super::pytest::extract(path, source, sources, &layout, tree.as_deref());
        let patch_params = parsed
            .as_mut()
            .map(|p| std::mem::take(&mut p.patch_params))
            .unwrap_or_default();
        let (mut file, mut names, mut scope) = parse_python_file(
            root,
            path,
            &roots,
            packages,
            source,
            tree.as_deref(),
            patch_params,
        );
        if let Some(parsed) = parsed {
            // Pytest imports these absolute names through the same roots as
            // explicit imports, including src layouts and namespace packages.
            file.imports.extend(parsed.plugins.iter().cloned());
            names.extend(parsed.plugins.iter().cloned());
            fixtures.insert(path.to_owned(), parsed);
        }
        if let Some(parsed) = tree.as_deref().filter(|_| source.contains("urlpatterns")) {
            urls.insert(path.to_owned(), http::read(parsed, source));
        }
        if let Some(tree) = tree.as_deref() {
            let calls;
            (file.runtime_files, file.runtime_links, calls) =
                reads::extract(path, tree, scope.as_mut(), sources.inventory());
            clients.insert(path.to_owned(), calls.with_lines(source));
        }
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

    let absolute = absolute.into_iter().collect();
    let bindings = bindings.into_iter().collect();
    let roots::Resolution {
        modules,
        mut gaps,
        packages,
        active,
    } = roots::resolve(
        root,
        all_files,
        (&roots, packages),
        &absolute,
        (&bindings, &fixtures),
        &mut facts,
        &sources.inventory().paths(),
    );
    let gaps_http = reads::project(&mut facts, &modules, clients.into_iter().collect());
    sources.record_python_client_gaps(root, gaps_http);
    reads::link_launches(root, all_files, &mut facts, &bindings, &packages, &mut gaps);
    http::mount(&mut facts, urls.into_iter().collect(), &packages);
    sources.record_unknown_fixture_users(unknown_users);
    names::link(&mut facts, &bindings, &modules, &active, &mut gaps);
    for file in facts.files.values_mut() {
        if let Some(symbols) = file.python_symbols.take() {
            let path = file.path.clone();
            facts.python_methods.add_file(&path, *symbols);
        }
    }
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
    patch_params: std::collections::BTreeSet<u32>,
) -> (LangFileFacts, Vec<String>, Option<Names>) {
    let text = strip_comments_keep_strings(source);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, packages);
    let package_root = package.as_ref().map(|name| {
        crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(name)))
    });
    let dir = package_root.as_deref();
    let mut scope =
        tree.map(|tree| Names::read(tree, path, package.as_deref(), dir, source, patch_params));
    let module = imports::python_module(package.as_deref(), package_root.as_deref(), path);
    let (imports, absolute) = match &mut scope {
        Some(scope) => scope.imports(),
        None => imports::extract_python_imports(&text, path, package.as_deref(), dir),
    };
    let declaration_lines = named_declarations(&symbols, python_decl_re());
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let file = LangFileFacts {
        path: path.to_path_buf(),
        python_symbols: tree.map(|tree| {
            Box::new(super::python_symbols::read(
                tree,
                source,
                scope.as_ref().map(|scope| &scope.relative_modules),
            ))
        }),
        package,
        module,
        imports,
        declarations,
        declaration_lines,
        references: extract_named(&symbols, python_ref_re()),
        routes: http::local_routes(scope.as_mut()),
        http_calls: super::http_clients::extract_python(&text, &symbols),
        http_call_facts: Vec::new(),
        mods: Vec::new(),
        ..Default::default()
    };
    (file, absolute, scope)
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
