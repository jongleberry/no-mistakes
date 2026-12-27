//! Go matches files or directories relative to the declaring package. Only
//! recursive descent below an actual match has the hidden-name exclusion.
use super::{push_file_edges, Edge, EdgeKind, PathInterner, SourceStore};
use crate::codebase::lang_frontends::LangFactMap;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_invocation::RepoPath;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub(super) fn resolve(
    go: &LangFactMap,
    resources: &[PathBuf],
    sources: &SourceStore,
    interner: &PathInterner,
    edges: &mut Vec<Edge>,
) {
    let mut packages: FxHashMap<&Path, Vec<(&Path, Regex)>> = FxHashMap::default();
    for (path, file) in &go.files {
        for pattern in &file.go_embeds {
            if let (Some(dir), Some(matcher)) = (path.parent(), compile(pattern)) {
                packages.entry(dir).or_default().push((path, matcher));
            }
        }
    }
    if packages.is_empty() {
        return;
    }
    let modules: FxHashSet<_> = resources
        .iter()
        .filter(|path| path.ends_with("go.mod"))
        .filter_map(|path| path.parent())
        .collect();
    for target in resources {
        for dir in target.ancestors().skip(1) {
            if let Some(patterns) = packages.get(dir) {
                let relative = RepoPath::relative_os_display(dir, target);
                for (file, matcher) in patterns {
                    if matcher.is_match(&relative)
                        && valid_name(&relative)
                        && sources
                            .inventory()
                            .classification_for_path(target)
                            .is_none_or(|kind| kind.is_lexical_file())
                    {
                        push_file_edges(edges, file, [target], EdgeKind::Resource, interner);
                    }
                }
            }
            if modules.contains(dir) {
                break;
            }
        }
    }
}

fn valid_name(relative: &str) -> bool {
    relative.split('/').all(|name| {
        !matches!(name, ".bzr" | ".git" | ".hg" | ".svn")
            && !name.ends_with('.')
            && name.chars().all(|c| {
                c.is_alphabetic() || c.is_ascii_digit() || "!#$%&()+,-.=@[]^_{}~ ".contains(c)
            })
    })
}

// path.Match has no brace expansion or recursive **. A question mark
// consumes one Unicode character and a leading ^ negates a character class.
fn compile(pattern: &str) -> Option<Regex> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\\.|[*]+|\?|\[(?:\\.|[^\\\]])+\]|[^\\*?\[]+").unwrap());
    let (glob, suffix) = match pattern.strip_prefix("all:") {
        Some(glob) => (glob, "(?:/.*)?"),
        None => (pattern, "(?:/[^._/][^/]*)*"),
    };
    if glob.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return None;
    }
    let mut expression = String::from("^");
    let mut offset = 0;
    for token in TOKEN.find_iter(glob) {
        if token.start() != offset {
            return None;
        }
        offset = token.end();
        let term = token.as_str();
        match term.as_bytes()[0] {
            b'*' => expression.push_str("[^/]*"),
            b'?' => expression.push_str("[^/]"),
            b'\\' => expression.push_str(&regex::escape(&term[1..])),
            b'[' => {
                // Even a negated range must not consume the path separator.
                expression.push_str("[[^/]&&");
                expression.push_str(&character_class(term)?);
                expression.push(']');
            }
            _ => expression.push_str(&regex::escape(term)),
        }
    }
    if offset != glob.len() {
        return None;
    }
    expression.push_str(suffix);
    expression.push('$');
    Regex::new(&expression).ok()
}

// Go has ranges and optional leading negation. Encode each endpoint so
// regex set operations and nested classes cannot change literal characters.
fn character_class(term: &str) -> Option<String> {
    use std::fmt::Write;
    let mut chars = term[1..term.len() - 1].chars().peekable();
    let mut out = String::from("[");
    if chars.next_if_eq(&'^').is_some() {
        out.push('^');
    }
    while chars.peek().is_some() {
        let first = endpoint(&mut chars)?;
        write!(out, "\\x{{{first:x}}}").ok()?;
        if chars.next_if_eq(&'-').is_some() {
            let last = endpoint(&mut chars)?;
            write!(out, "-\\x{{{last:x}}}").ok()?;
        }
    }
    out.push(']');
    Some(out)
}

fn endpoint(chars: &mut impl Iterator<Item = char>) -> Option<u32> {
    match chars.next()? {
        '-' => None,
        '\\' => chars.next().map(u32::from),
        literal => Some(u32::from(literal)),
    }
}
