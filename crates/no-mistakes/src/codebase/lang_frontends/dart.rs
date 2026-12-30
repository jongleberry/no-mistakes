use super::declaration_lines::named_declarations;
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_with_details, read_manifest, SourceLanguage};
use super::strip::strip_comments_keep_strings;
#[path = "dart_directives.rs"]
mod directives;
#[path = "dart_http.rs"]
mod http;
#[path = "dart_visibility.rs"]
mod visibility;
use crate::codebase::ts_source::SourceStore;
pub(crate) use http::extract_http_call_facts;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_dart_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let mut names = HashMap::new();
    let mut unread_manifests = Vec::new();
    for package_root in &roots {
        let pubspec = package_root.join("pubspec.yaml");
        match read_manifest(pubspec, SourceLanguage::Dart, sources) {
            Ok(source) => names.extend(
                source
                    .and_then(|source| pubspec_name(&source))
                    .map(|name| (package_root.clone(), name)),
            ),
            Err(path) => unread_manifests.push(path),
        }
    }
    let files = files_under(all_files, &roots, "dart");
    let (mut facts, libraries) =
        collect_with_details(files, SourceLanguage::Dart, sources, |path, source| {
            parse_dart_file(path, &roots, packages, &names, source)
        });
    visibility::resolve(&mut facts, libraries);
    for (dir, name) in names {
        facts
            .import_roots
            .entry(name)
            .or_default()
            .insert(dir.join("lib"));
    }
    facts.unread_files.extend(unread_manifests);
    facts
}

fn parse_dart_file(
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    names: &HashMap<PathBuf, String>,
    source: &str,
) -> (LangFileFacts, visibility::Library) {
    let text = strip_comments_keep_strings(source);
    let symbols = super::strip::mask_strings(&text);
    let package = owning_package(path, roots, packages);
    let package_root = roots
        .iter()
        .zip(packages.iter())
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(root, _)| root.clone());
    let package_name = package_root
        .as_ref()
        .and_then(|root| names.get(root))
        .cloned();
    let module = package_root
        .as_ref()
        .and_then(|root| dart_module(path, root, package_name.as_deref()));
    let declaration_lines = named_declarations(&symbols, dart_decl_re());
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let (tree, http_call_facts) = http::parse(source);
    let mut directives = directives::extract(tree.as_ref(), source);
    let imports = extract_dart_imports(
        &mut directives,
        path,
        package_root.as_deref(),
        package_name.as_deref(),
    );
    let library = visibility::Library::new(path, directives, tree.as_ref(), source);
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    let file = LangFileFacts {
        path: path.to_path_buf(),
        package,
        module,
        imports,
        declarations,
        declaration_lines,
        references: library.uses.keys().cloned().collect(),
        route_handlers: Vec::new(),
        routes: Vec::new(),
        http_calls,
        http_call_facts,
        queue_enqueues: Vec::new(),
        queue_workers: Vec::new(),
        mods: Vec::new(),
        ..Default::default()
    };
    (file, library)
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

fn extract_dart_imports(
    directives: &mut [directives::Directive],
    path: &Path,
    package_root: Option<&Path>,
    package_name: Option<&str>,
) -> Vec<String> {
    let mut values: Vec<String> = directives
        .iter_mut()
        .filter_map(|directive| {
            if directive.uri.starts_with("package:") {
                return Some(directive.uri.clone());
            }
            // Resolve once. Symbol reports still display the library-relative URI.
            let relative = path.parent()?.join(&directive.uri);
            let resolved = crate::codebase::ts_resolver::normalize_path(&relative);
            let module = package_root.and_then(|root| dart_module(&resolved, root, package_name));
            directive.target = Some(resolved);
            module
        })
        .collect();
    values.sort();
    values.dedup();
    values
}

fn pubspec_name(source: &str) -> Option<String> {
    pubspec_name_re()
        .captures(source)
        .and_then(|cap| cap.get(1).map(|m| m.as_str().to_string()))
}

/// Whether the source declares a `main` function at the top level, the entry
/// point `dart test` needs. Strings and comments are masked first so only real
/// code counts; a `main` nested inside a class or another function sits at a
/// deeper brace level and does not qualify. When in doubt the caller keeps the
/// file in the plan, so this scan favors finding a `main`.
pub(crate) fn declares_top_level_main(source: &str) -> bool {
    let text = strip_comments_keep_strings(source);
    let masked = super::strip::mask_strings(&text);
    let mut depth = 0usize;
    let bytes = masked.as_bytes();
    let mut positions = Vec::new();
    for &byte in bytes {
        match byte {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        positions.push(depth);
    }
    main_re().find_iter(&masked).any(|hit| {
        // Depth recorded after the byte before the match: zero means `main`
        // sits at the top level.
        hit.start() == 0 || positions.get(hit.start() - 1).copied().unwrap_or(0) == 0
    })
}

fn main_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\bmain\s*\(").expect("main"))
}

fn dart_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:class|mixin|enum|extension(?:\s+type)?|typedef)\s+([A-Z][A-Za-z0-9_]*)")
            .expect("decl")
    })
}

fn pubspec_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*name:\s*['"]?([A-Za-z_][\w]*)['"]?\s*(?:#.*)?$"#).expect("pubspec")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "dart_tests.rs"]
mod tests;
