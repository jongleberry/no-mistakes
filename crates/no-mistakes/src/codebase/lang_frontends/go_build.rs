use super::{
    configured_roots, exclude_nested_go_modules, files_under, folder_import_path,
    folder_only_modules, parse_go_file, vendored_modules, HashMap, LangFactMap, Path, PathBuf,
};
use crate::codebase::lang_frontends::source_text::{
    collect_files_parallel, read_frontend_source, read_or_record, SourceLanguage,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::GoBuild;
use no_mistakes_invocation::RepoPath;

pub(crate) fn collect_go_facts(
    root: &Path,
    all_files: &[PathBuf],
    modules: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    collect(root, all_files, modules, sources, None)
}

pub(crate) fn collect(
    root: &Path,
    all_files: &[PathBuf],
    modules: &[String],
    sources: &SourceStore,
    build: Option<&GoBuild>,
) -> LangFactMap {
    let roots = configured_roots(root, modules);
    let mut files =
        exclude_nested_go_modules(files_under(all_files, &roots, "go"), &roots, all_files);
    let mut unread_manifests = Vec::new();
    let manifests: HashMap<PathBuf, Option<String>> = roots
        .iter()
        .map(|f| {
            (
                f.clone(),
                folder_import_path(f, root, sources, &mut unread_manifests),
            )
        })
        .collect();
    let mut failures = Vec::new();
    if let Some(build) = build {
        files.retain(|path| {
            filename_matches(path, build)
                && read_or_record(path, SourceLanguage::Go, sources)
                    .and_then(|text| matches_header(&text, build))
                    .unwrap_or_else(|| {
                        failures.push(path.clone());
                        false
                    })
        });
    }
    let hs = dashmap::DashMap::new();
    let parse =
        |p: &Path, s: &str| parse_go_file(p, &roots, modules, &manifests, root, s, Some(&hs));
    let mut facts = collect_files_parallel(files, SourceLanguage::Go, sources, parse);
    super::http::link_cross_file(&mut facts, hs.into_iter().collect());
    facts.suffix_modules = folder_only_modules(&facts, &roots, &manifests, root);
    facts.vendored_modules = vendored_modules(&facts, root);
    super::super::go_interfaces::normalize(&mut facts);
    if !failures.is_empty() {
        let f: Vec<_> = failures
            .iter()
            .map(|p| RepoPath::relative_os_display(root, p))
            .collect();
        eprintln!(
            "{}",
            serde_json::json!({"level": "warning", "kind": "go_build_constraints", "message": "Cannot read source or evaluate Go build constraints", "unanalyzable": f})
        );
    }
    facts.scanned_files += failures.len();
    facts.unread_files.extend(failures);
    for (dir, name) in manifests {
        facts
            .import_roots
            .entry(name.unwrap_or_default())
            .or_default()
            .insert(dir);
    }
    facts.unread_files.extend(unread_manifests);
    facts
}

/// Whether `path` compiles under `build` (`None` when unreadable or malformed).
pub(crate) fn file_matches_build(p: &Path, build: &GoBuild, src: &SourceStore) -> Option<bool> {
    if !filename_matches(p, build) {
        return Some(false);
    }
    read_frontend_source(p, src)
        .ok()
        .and_then(|t| matches_header(&t, build))
}

const UNIX: &str =
    "aix android darwin dragonfly freebsd hurd illumos ios linux netbsd openbsd solaris";
const OTHER: &str = "js nacl plan9 wasip1 windows zos";
const ARCH: &str = "386 amd64 amd64p32 arm armbe arm64 arm64be loong64 mips mipsle mips64 mips64le mips64p32 mips64p32le ppc ppc64 ppc64le riscv riscv64 s390 s390x sparc sparc64 wasm";

fn has(list: &str, tag: &str) -> bool {
    list.split_whitespace().any(|item| item == tag)
}

fn platform(build: &GoBuild, tag: &str) -> bool {
    tag == build.goos
        || matches!(
            (build.goos.as_str(), tag),
            ("android", "linux") | ("ios", "darwin") | ("illumos", "solaris")
        )
}

pub(crate) fn filename_matches(path: &Path, build: &GoBuild) -> bool {
    let name = RepoPath::slash_os_display(Path::new(path.file_name().unwrap_or_default()));
    if name.starts_with(['.', '_']) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default();
    let Some((_, suffix)) = stem.split_once('_') else {
        return true;
    };
    let mut parts = suffix.strip_suffix("_test").unwrap_or(suffix).rsplit('_');
    let mut last = parts.next().unwrap_or_default();
    if has(ARCH, last) {
        if !enabled(build, last) {
            return false;
        }
        last = parts.next().unwrap_or_default();
    }
    !(has(UNIX, last) || has(OTHER, last)) || enabled(build, last)
}

fn enabled(b: &GoBuild, tag: &str) -> bool {
    platform(b, tag)
        || tag == b.goarch
        || (tag == "unix" && has(UNIX, &b.goos))
        || b.tags.iter().any(|s| s == tag)
}

enum HeaderLine {
    Modern(bool),
    Legacy(Option<bool>),
    Blank,
    Comment,
}

peg::parser! {
 grammar constraints(b: &GoBuild) for str {
    rule ws() = [' '|'\t'|'\r']*
    rule space() = [' '|'\t']+
    rule tag() -> bool = t:$([c if c.is_alphanumeric() || c=='_' || c=='.']+) {enabled(b,t)}
    rule atom(depth: usize) -> bool = ("" {? if depth < 64 {Ok(())} else {Err("constraint nesting limit")} }) "(" ws() v:expr(depth+1) ws() ")" {v} / tag()
    rule term(depth: usize) -> bool = "!" ws() v:atom(depth) {!v} / atom(depth)
    rule and(depth: usize) -> bool = v:term(depth) ++ (ws() "&&" ws()) {v.into_iter().all(|x|x)}
    rule expr(depth: usize) -> bool = v:and(depth) ++ (ws() "||" ws()) {v.into_iter().any(|x|x)}
    rule legacy_tag() -> bool = "!" v:tag() {!v} / tag()
    rule group() -> bool = v:legacy_tag() ++ "," {v.into_iter().all(|x|x)}
    rule legacy() -> bool = v:group() ++ space() {v.into_iter().any(|x|x)}
    rule modern() = "//go:build" ![^' '|'\t'|'\r'|'\n']
    rule old() = "//" ws() "+build" ![^' '|'\t'|'\r'|'\n']
    rule block() = "/*" (!"*/" [_])* "*/"
    rule comment() = "//" [^'\n']*
    rule directive() -> HeaderLine =
        modern() space() v:expr(0) ws() {HeaderLine::Modern(v)}
    rule line() -> HeaderLine =
        directive()
        / old() space() v:legacy() ws() &"\n" {HeaderLine::Legacy(Some(v))}
        / old() [^'\n']* {HeaderLine::Legacy(None)}
        / !modern() comment() {HeaderLine::Comment}
        / {HeaderLine::Blank}
    // A block ends the legacy prefix. Modern directives still count on fresh lines.
    rule after_block() -> HeaderLine =
        (block() ws())+ comment()? {HeaderLine::Comment}
        / directive()
        / !modern() comment()? {HeaderLine::Comment}
    #[no_eof]
    pub rule header() -> Vec<HeaderLine> =
        "\u{feff}"? prefix:(ws() l:line() "\n" {l})*
        ws() !modern() rest:(ws() l:after_block() "\n" {l})* ws() !modern()
        {prefix.into_iter().chain(rest).collect()}
 }
}

pub(crate) fn matches_header(text: &str, build: &GoBuild) -> Option<bool> {
    let mut modern = None;
    let mut legacy = true;
    // Only a blank line in the leading comment prefix commits pending constraints.
    let mut pending = Some(true);
    for line in constraints::header(text, build).ok()? {
        match line {
            HeaderLine::Modern(value) => {
                if modern.replace(value).is_some() {
                    return None;
                }
            }
            HeaderLine::Legacy(value) => pending = pending.zip(value).map(|(a, b)| a && b),
            HeaderLine::Blank => legacy = pending?,
            HeaderLine::Comment => {}
        }
    }
    Some(modern.unwrap_or(legacy))
}
