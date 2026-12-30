use super::declaration_lines::{named_declarations, DeclarationLines};
use super::facts::{configured_roots, files_under, owning_package, LangFactMap, LangFileFacts};
use super::source_text::{collect_files_parallel, SourceLanguage};
use super::strip::strip_comments_keep_strings;
#[path = "php_http.rs"]
mod http;
#[path = "php_queue.rs"]
mod queue;
use crate::codebase::ts_source::SourceStore;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
pub(crate) fn collect_php_facts(
    root: &Path,
    all_files: &[PathBuf],
    apps: &[String],
    framework: Option<&str>,
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, apps);
    let mut files = files_under(all_files, &roots, "php");
    for root in &roots {
        let composer = crate::config::resolve(root, Path::new("composer.json"));
        if all_files.iter().any(|path| path == &composer) {
            files.push(composer);
        }
    }
    let laravel = framework.is_some_and(|name| name.eq_ignore_ascii_case("laravel"));
    let symfony = framework.is_some_and(|name| name.eq_ignore_ascii_case("symfony"));
    if symfony {
        files.extend(files_under(all_files, &roots, "yaml"));
        files.extend(files_under(all_files, &roots, "yml"));
    }
    let mut facts = collect_files_parallel(files, SourceLanguage::Php, sources, |path, source| {
        parse_php_file(path, &roots, apps, laravel, symfony, source, sources)
    });
    let declarations = imports::declarations(&facts);
    imports::link(&mut facts, &declarations);
    if laravel {
        queue::link_laravel(&mut facts);
    }
    if symfony {
        messenger::link(&mut facts, &declarations);
        services::link(&mut facts, &roots, apps, sources, &declarations);
    }
    facts
}
#[path = "php_imports.rs"]
mod imports;
pub(crate) use imports::{extract_tree_facts, PhpTreeFacts};
mod messenger;
mod services;
fn parse_php_file(
    path: &Path,
    roots: &[PathBuf],
    apps: &[String],
    laravel: bool,
    symfony: bool,
    source: &str,
    sources: &SourceStore,
) -> LangFileFacts {
    let ext = path.extension().and_then(|ext| ext.to_str());
    if matches!(ext, Some("yaml" | "yml")) {
        return http::yaml_route_facts(path, roots, apps, source);
    }
    let text = strip_comments_keep_strings(source);
    let (php_names, declaration_lines) = imports::take_or_parse(path, source, sources)
        .map_or_else(
            || (None, Default::default()),
            |facts| (Some(facts.names), facts.declarations),
        );
    let (classes, declaration_lines): (Vec<_>, _) = declaration_lines.into_iter().unzip();
    let uses = php_use_bindings(&text);
    let requires = queue::extract_php_requires(&text);
    LangFileFacts {
        path_modules: requires.clone(),
        path: path.to_path_buf(),
        package: owning_package(path, roots, apps),
        module: classes.first().cloned().or_else(|| {
            path.file_stem()
                .map(|name| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(name)))
        }),
        imports: {
            let mut imports = extract_php_uses(&text, &uses);
            imports.extend(requires);
            imports
        },
        declarations: classes,
        declaration_lines,
        references: extract_named(&text, php_use_re()),
        route_handlers: http::extract_php_routes(&text, laravel, symfony),
        routes: Vec::new(),
        http_calls: super::http_clients::extract_php(&text),
        http_call_facts: Vec::new(),
        queue_enqueues: if laravel {
            queue::laravel_jobs(php_names.as_deref())
        } else if symfony {
            queue::messenger_jobs(php_names.as_deref())
        } else {
            Vec::new()
        },
        php_names,
        mods: Vec::new(),
        ..Default::default()
    }
}
pub(super) fn php_classes(source: &str) -> DeclarationLines {
    let namespace = php_namespace_re()
        .captures(source)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().replace('\\', "."));
    let mut names = named_declarations(source, php_class_re());
    if let Some(namespace) = namespace {
        let qualified: Vec<_> = names
            .iter()
            .map(|(name, line)| (format!("{namespace}.{name}"), *line))
            .collect();
        names.extend(qualified);
    }
    names
}
pub(super) fn extract_named(source: &str, re: &Regex) -> Vec<String> {
    let mut values: Vec<String> = re
        .captures_iter(source)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().replace('\\', ".")))
        .collect();
    values.sort();
    values.dedup();
    values
}
fn php_namespace_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*namespace\s+([A-Za-z_\\][A-Za-z0-9_\\]*)").expect("ns"))
}
type PhpUse<'a> = (Option<&'a str>, String);

fn php_use_bindings(source: &str) -> Vec<PhpUse<'_>> {
    let mut uses = Vec::new();
    for cap in php_use_re().captures_iter(source) {
        // A group prefix isn't a binding. Its members are expanded below.
        if !cap[1].ends_with('\\') {
            uses.push((cap.get(2).map(|m| m.as_str()), cap[1].replace('\\', ".")));
        }
    }
    for cap in php_group_use_re().captures_iter(source) {
        let prefix = cap[1].replace('\\', ".");
        for member in cap.get(2).map_or("", |m| m.as_str()).split(',') {
            let mut tokens = member.split_whitespace();
            if let Some(name) = tokens.next() {
                let alias = tokens
                    .find(|word| word.eq_ignore_ascii_case("as"))
                    .and_then(|_| tokens.next());
                uses.push((alias, format!("{prefix}.{name}")));
            }
        }
    }
    uses
}

fn extract_php_uses(source: &str, uses: &[PhpUse<'_>]) -> Vec<String> {
    let mut imports = extract_named(source, php_use_re());
    for (alias, target) in uses {
        imports.push(target.clone());
        if let Some(alias) = alias {
            imports.push(format!("{alias}={target}"));
        }
    }
    imports.sort();
    imports.dedup();
    imports
}
fn php_group_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*use\s+([A-Za-z_\\][A-Za-z0-9_\\]*)\\\{([^}]+)\}").expect("group use")
    })
}
fn php_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?m)^\s*use\s+([A-Za-z_\\][A-Za-z0-9_\\]*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?",
        )
        .expect("use")
    })
}

fn php_class_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?m)^\s*(?:final\s+|abstract\s+|readonly\s+)*(?:class|interface|trait|enum)\s+([A-Za-z_][A-Za-z0-9_]*)",
        )
        .expect("class")
    })
}
