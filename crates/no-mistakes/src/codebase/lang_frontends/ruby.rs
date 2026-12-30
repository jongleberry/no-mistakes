use super::declaration_lines::DeclarationLines;
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_with_details, SourceLanguage};
use super::strip::strip_comments_keep_strings;
#[path = "ruby_http.rs"]
mod http;
#[path = "ruby_queue.rs"]
mod queue;
#[path = "ruby_zeitwerk.rs"]
mod zeitwerk;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn collect_ruby_facts(
    root: &Path,
    all_files: &[PathBuf],
    apps: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, apps);
    let files = files_under(all_files, &roots, "rb");
    let (mut facts, details) =
        collect_with_details(files, SourceLanguage::Ruby, sources, |path, source| {
            parse_ruby_file(path, &roots, apps, source, sources)
        });
    let mut reads = Vec::with_capacity(details.len());
    for (path, info, linked) in details {
        if !linked.is_empty() {
            facts.unresolved_loads.insert(path.clone(), linked);
        }
        reads.push((path, info));
    }
    sources.ruby_mixin_gaps.get_or_init(|| {
        reads
            .iter()
            .filter_map(|(path, info)| Some((path.clone(), info.unresolved_mixin?)))
            .collect()
    });
    zeitwerk::attach_zeitwerk_refs(&mut facts, reads);
    facts
}

fn parse_ruby_file(
    path: &Path,
    roots: &[PathBuf],
    apps: &[String],
    source: &str,
    sources: &SourceStore,
) -> (LangFileFacts, (PathBuf, zeitwerk::Reads, Vec<PathBuf>)) {
    let text = strip_comments_keep_strings(source);
    let mut reads = zeitwerk::Reads::default();
    let mut imports = Vec::new();
    let code = super::syntax_mask::ruby(source, |node| {
        reads.record(source, node);
        if let Some(load) = autoload_path(source, node) {
            // Standalone Minitest puts the configured suite’s lib on LOAD_PATH.
            let feature = load.strip_suffix(".rb").unwrap_or(load);
            imports.push(feature.to_owned());
            imports.push(format!("lib/{feature}"));
        }
    });

    let declaration_lines = extract_ruby_declarations(&code);
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let mut linked = Vec::new();
    let facts = LangFileFacts {
        path: path.to_path_buf(),
        package: owning_package(path, roots, apps),
        // `files_under` already scoped this path to a configured root, so the
        // module key is always present.
        module: ruby_module_key(path, roots),
        imports: extract_requires(&text, path, roots, sources, &mut linked, imports),
        declarations,
        declaration_lines,
        references: reads.names.keys().cloned().collect(),
        route_handlers: http::extract_routes(&text),
        routes: Vec::new(),
        http_calls: super::http_clients::extract_ruby(&text),
        http_call_facts: Vec::new(),
        queue_enqueues: queue::extract_enqueues(&text),
        queue_workers: queue::extract_workers(&text),
        mods: Vec::new(),
        ..Default::default()
    };
    (facts, (path.to_owned(), reads, linked))
}

#[path = "ruby_autoload.rs"]
mod autoload;
use autoload::autoload_path;

fn ruby_module_key(path: &Path, roots: &[PathBuf]) -> Option<String> {
    let root = roots
        .iter()
        .filter(|candidate| path.starts_with(candidate))
        .max_by_key(|candidate| candidate.components().count())?;
    let rel = path.strip_prefix(root).ok()?;
    let key = no_mistakes_invocation::RepoPath::slash_os_display(rel);
    Some(key.trim_end_matches(".rb").to_string())
}

fn extract_requires(
    source: &str,
    path: &Path,
    roots: &[PathBuf],
    sources: &SourceStore,
    linked: &mut Vec<PathBuf>,
    mut imports: Vec<String>,
) -> Vec<String> {
    imports.extend(extract_named(source, ruby_require_re()));
    for rel in extract_named(source, ruby_require_relative_re()) {
        let parent = path.parent().unwrap_or(path);
        let resolved =
            crate::codebase::ts_resolver::normalize_path(&parent.join(rel).with_extension("rb"));
        if sources.plan_links.get().is_some_and(|links| {
            resolved
                .ancestors()
                .any(|p| links.directory_links.contains(p))
        }) {
            // A relative load through a link cannot name a same-stem local module.
            linked.push(resolved);
            continue;
        }
        if let Some(key) = ruby_module_key(&resolved, roots) {
            imports.push(key);
        }
        if let Some(stem) = resolved.file_stem() {
            imports.push(no_mistakes_invocation::RepoPath::slash_os_display(
                Path::new(stem),
            ));
        }
    }
    imports.sort();
    imports.dedup();
    imports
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

fn ruby_require_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"\brequire\s+["']([^"']+)["']"#).expect("require"))
}

fn ruby_require_relative_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"\brequire_relative\s+["']([^"']+)["']"#).expect("rel"))
}

fn extract_ruby_declarations(source: &str) -> DeclarationLines {
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut names = DeclarationLines::new();
    for (index, line) in source.lines().enumerate() {
        let indent = line.chars().take_while(|ch| ch.is_whitespace()).count();
        while stack.last().is_some_and(|(depth, _)| *depth >= indent) {
            stack.pop();
        }
        if let Some(name) = ruby_decl_re()
            .captures(line)
            .and_then(|cap| cap.get(1))
            .map(|m| m.as_str().to_string())
        {
            let qualified = if stack.is_empty() || name.contains("::") {
                name.clone()
            } else {
                format!(
                    "{}::{name}",
                    stack
                        .iter()
                        .map(|(_, part)| part.as_str())
                        .collect::<Vec<_>>()
                        .join("::")
                )
            };
            names.entry(qualified).or_insert(index as u32 + 1);
            names.entry(name.clone()).or_insert(index as u32 + 1);
            stack.push((indent, name));
        }
    }
    names
}

fn ruby_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*(?:class|module)\s+([A-Z][\w:]*)").expect("decl"))
}
