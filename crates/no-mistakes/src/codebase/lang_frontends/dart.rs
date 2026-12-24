use super::declaration_lines::named_declarations;
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::strip::strip_comments_keep_strings;
#[path = "dart_directives.rs"]
mod directives;
#[path = "dart_header.rs"]
mod header;
#[path = "dart_http.rs"]
mod http;
#[path = "dart_libraries.rs"]
mod libraries;
#[path = "dart_packages.rs"]
mod packages;
use crate::codebase::ts_source::SourceStore;
use directives::{DartDirectives, DartUri};
use header::DartReach;
pub(crate) use header::{DartGap, DartHeader};
pub(crate) use http::extract_http_call_facts;
pub(crate) use libraries::DartLibraries;
use packages::{DartPackages, DartTarget};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_dart_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let names = DartPackages::read(root, all_files, &roots, sources);
    let files = files_under(all_files, &roots, "dart");
    let mut facts = super::facts::collect_files_parallel(files, |path| {
        parse_dart_file(path, &roots, packages, &names, sources)
    });
    libraries::link_libraries(&mut facts, root, &roots);
    facts
}

fn parse_dart_file(
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    names: &DartPackages,
    sources: &SourceStore,
) -> Option<LangFileFacts> {
    let source = sources.read_path(path).ok()?;
    let text = strip_comments_keep_strings(&source);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, packages);
    let package_root = roots
        .iter()
        .zip(packages.iter())
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(root, _)| root.clone());
    let package_name = package_root.as_ref().and_then(|root| names.name_of(root));
    let module = package_root
        .as_ref()
        .and_then(|root| dart_module(path, root, package_name));
    let declaration_lines = named_declarations(&symbols, dart_decl_re());
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let tree = directives::parse(&source);
    let http_call_facts = http::http_call_facts_in(&tree, &source);
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    let directives = directives::read(&tree, &source);
    let imports = extract_dart_imports(
        &directives.uris,
        path,
        package_root.as_deref(),
        package_name,
    );
    Some(LangFileFacts {
        dart: Box::new(dart_header(directives, path, names)),
        path: path.to_path_buf(),
        package,
        module,
        imports,
        declarations,
        declaration_lines,
        references: extract_named(&symbols, dart_ref_re()),
        route_handlers: Vec::new(),
        routes: Vec::new(),
        http_calls,
        http_call_facts,
        queue_enqueues: Vec::new(),
        queue_workers: Vec::new(),
        mods: Vec::new(),
        ..Default::default()
    })
}

fn dart_module(path: &Path, package_root: &Path, package_name: Option<&str>) -> Option<String> {
    let rel = path.strip_prefix(package_root).ok()?;
    let rel = no_mistakes_invocation::RepoPath::slash_os_display(rel);
    if let Some(name) = package_name {
        if let Some(rest) = rel.strip_prefix("lib/") {
            return Some(format!("package:{name}/{rest}"));
        }
    }
    Some(rel)
}

/// The paths that each URI can mean, and the directives that lead nowhere.
fn dart_header(directives: DartDirectives, path: &Path, names: &DartPackages) -> DartHeader {
    let unreadable = directives.unreadable.into_iter().map(|line| {
        let detail = "a directive cannot be read".to_string();
        DartGap::new(path, line, None, detail)
    });
    let mut header = DartHeader {
        part_of_name: directives.part_of_name,
        gaps: unreadable.collect(),
        ..DartHeader::default()
    };
    for DartUri { link, line, uri } in directives.uris {
        match names.resolve(path, &uri) {
            DartTarget::Files(paths) => header.reaches.push(DartReach {
                link,
                line,
                uri,
                paths,
            }),
            DartTarget::Unknown(found) => {
                let package = match found.unread {
                    Some(error) => format!("whose `pubspec.yaml` could not be read ({error})"),
                    None => "without a name".to_string(),
                };
                let file = found.file;
                let detail = format!("no `pubspec.yaml` has the package name in `{uri}`, which can mean `{file}` in a package {package}");
                header
                    .gaps
                    .push(DartGap::new(path, line, Some(link), detail));
            }
            DartTarget::External => {}
        }
    }
    header
}

fn extract_dart_imports(
    uris: &[DartUri],
    path: &Path,
    package_root: Option<&Path>,
    package_name: Option<&str>,
) -> Vec<String> {
    let mut values: Vec<String> = uris
        .iter()
        .filter_map(|found| resolve_dart_uri(&found.uri, path, package_root, package_name))
        .collect();
    values.sort();
    values.dedup();
    values
}

fn resolve_dart_uri(
    uri: &str,
    path: &Path,
    package_root: Option<&Path>,
    package_name: Option<&str>,
) -> Option<String> {
    if uri.starts_with("dart:") || uri.contains('*') {
        return None;
    }
    if uri.starts_with("package:") {
        return Some(uri.to_string());
    }
    let dir = path.parent()?;
    let resolved = crate::codebase::ts_resolver::normalize_path(&dir.join(uri));
    package_root.and_then(|root| dart_module(&resolved, root, package_name))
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

fn dart_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:class|mixin|enum|extension(?:\s+type)?|typedef)\s+([A-Z][A-Za-z0-9_]*)")
            .expect("decl")
    })
}

fn dart_ref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*)\b").expect("ref"))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "dart_tests.rs"]
mod tests;
