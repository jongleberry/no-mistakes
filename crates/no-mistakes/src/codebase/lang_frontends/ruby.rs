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
    let (mut facts, reads) =
        collect_with_details(files, SourceLanguage::Ruby, sources, |path, source| {
            parse_ruby_file(path, &roots, apps, source)
        });
    zeitwerk::attach_zeitwerk_refs(&mut facts, reads);
    facts
}

fn parse_ruby_file(
    path: &Path,
    roots: &[PathBuf],
    apps: &[String],
    source: &str,
) -> (LangFileFacts, (PathBuf, zeitwerk::Reads)) {
    let text = strip_comments_keep_strings(source);
    let mut reads = zeitwerk::Reads::new();
    let code = super::syntax_mask::ruby(source, |node| {
        if let Some(name) = static_const(source, node) {
            reads
                .entry(name.to_owned())
                .or_default()
                .insert(zeitwerk::nesting(source, node));
        }
    });

    let declaration_lines = extract_ruby_declarations(&code);
    let (declarations, declaration_lines) = declaration_lines.into_iter().unzip();
    let facts = LangFileFacts {
        path: path.to_path_buf(),
        package: owning_package(path, roots, apps),
        // `files_under` already scoped this path to a configured root, so the
        // module key is always present.
        module: ruby_module_key(path, roots),
        imports: extract_requires(&text, path, roots),
        declarations,
        declaration_lines,
        references: reads.keys().cloned().collect(),
        route_handlers: http::extract_routes(&text),
        routes: Vec::new(),
        http_calls: super::http_clients::extract_ruby(&text),
        http_call_facts: Vec::new(),
        queue_enqueues: queue::extract_enqueues(&text),
        queue_workers: queue::extract_workers(&text),
        mods: Vec::new(),
        ..Default::default()
    };
    (facts, (path.to_owned(), reads))
}

fn ruby_module_key(path: &Path, roots: &[PathBuf]) -> Option<String> {
    let root = roots
        .iter()
        .filter(|candidate| path.starts_with(candidate))
        .max_by_key(|candidate| candidate.components().count())?;
    let rel = path.strip_prefix(root).ok()?;
    let key = no_mistakes_invocation::RepoPath::slash_os_display(rel);
    Some(key.trim_end_matches(".rb").to_string())
}

fn extract_requires(source: &str, path: &Path, roots: &[PathBuf]) -> Vec<String> {
    let mut imports = extract_named(source, ruby_require_re());
    for rel in extract_named(source, ruby_require_relative_re()) {
        let parent = path.parent().unwrap_or(path);
        let resolved =
            crate::codebase::ts_resolver::normalize_path(&parent.join(rel).with_extension("rb"));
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

// Only a constant read is a dependency. In particular the nested class in
// "module Admin; class Price; end; end" does not read the top-level Price.
fn static_const<'a>(source: &'a str, node: tree_sitter::Node<'_>) -> Option<&'a str> {
    if !matches!(node.kind(), "constant" | "scope_resolution") {
        return None;
    }
    let parent = node.parent()?;
    let is_field = |field| parent.child_by_field_name(field) == Some(node);
    match parent.kind() {
        "scope_resolution" => return None,
        "class" | "module" if is_field("name") && node.kind() == "constant" => return None,
        "method" | "singleton_method" if is_field("name") => return None,
        "assignment" if is_field("left") => return None,
        "call" if is_field("method") => return None,
        _ => {}
    }
    let name = source[node.byte_range()].trim_start_matches("::");
    if source[node.end_byte()..]
        .trim_start()
        .starts_with(".constantize")
    {
        return None;
    }
    ruby_const_re().is_match(name).then_some(name)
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

fn ruby_const_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Z][A-Za-z0-9_]*(?:::[A-Z][A-Za-z0-9_]*)*$").expect("const"))
}
