use crate::codebase::lang_frontends::{mask_strings, strip_comments_keep_strings};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::Path;
use std::sync::Arc;

pub(super) fn first_name_line(sources: &SourceStore, path: &Path, name: &str) -> Option<u32> {
    let (code, _) = search_texts(sources, path)?;
    qualified_line(&code, name).or_else(|| short_line(&code, name))
}

pub(super) fn reference_line(sources: &SourceStore, path: &Path, name: &str) -> u32 {
    search_texts(sources, path)
        .and_then(|(code, string_fallback)| {
            qualified_line(&code, name)
                .or_else(|| {
                    string_fallback
                        .as_deref()
                        .and_then(|t| qualified_line(t, name))
                })
                .or_else(|| short_line(&code, name))
                .or_else(|| string_fallback.as_deref().and_then(|t| short_line(t, name)))
        })
        .unwrap_or(1)
}

/// The text that the facts were read from. Only C# facts decode UTF-16.
fn read_text(sources: &SourceStore, path: &Path) -> Option<Arc<str>> {
    if path.extension().is_none_or(|extension| extension != "cs") {
        return reread_source(sources, path);
    }
    // The facts already read this file, or record it as unread.
    // ast-grep-ignore: no-discarded-source-read
    SourceStore::read_any_encoding(Some(sources), path).ok()
}

fn search_texts(sources: &SourceStore, path: &Path) -> Option<(String, Option<String>)> {
    let source = read_text(sources, path)?;
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => Some((
            crate::codebase::lang_frontends::mask_rust_code(&source),
            None,
        )),
        Some("swift") => Some((crate::codebase::rules::swift_code_mask(&source), None)),
        Some("cs") => Some((crate::codebase::rules::csharp_code_mask(&source), None)),
        _ => {
            let text = strip_comments_keep_strings(&source);
            let code = mask_strings(&text);
            Some((code, Some(text)))
        }
    }
}

fn qualified_line(source: &str, name: &str) -> Option<u32> {
    let qualified = qualified_needles(name);
    find_line(source, |line| {
        qualified.iter().any(|needle| contains_word(line, needle))
    })
}

fn short_line(source: &str, name: &str) -> Option<u32> {
    let short = name
        .rsplit(['.', '\\', ':'])
        .find(|part| !part.is_empty())?;
    if short == name {
        return None;
    }
    find_line(source, |line| contains_word(line, short))
}

fn find_line(source: &str, matches: impl Fn(&str) -> bool) -> Option<u32> {
    source
        .lines()
        .position(matches)
        .map(|index| index as u32 + 1)
}

pub(super) fn first_import_line(
    sources: &SourceStore,
    path: &Path,
    specifier: &str,
) -> Option<u32> {
    literal_line(sources, path, specifier).or_else(|| {
        specifier
            .rsplit(['/', '.'])
            .next()
            .filter(|segment| *segment != specifier && !segment.is_empty())
            .and_then(|segment| first_name_line(sources, path, segment))
    })
}

fn literal_line(sources: &SourceStore, path: &Path, specifier: &str) -> Option<u32> {
    if specifier.is_empty() {
        return None;
    }
    let source = read_text(sources, path)?;
    let text = strip_comments_keep_strings(&source);
    let masked = mask_strings(&text);
    for (index, (line, masked_line)) in text.lines().zip(masked.lines()).enumerate() {
        if has_exact_quoted(line, specifier) || contains_word(masked_line, specifier) {
            return Some((index as u32) + 1);
        }
    }
    None
}

fn has_exact_quoted(line: &str, specifier: &str) -> bool {
    ['"', '\'', '`'].iter().any(|quote| {
        let wrapped = format!("{quote}{specifier}{quote}");
        line.contains(&wrapped)
    })
}

fn qualified_needles(name: &str) -> Vec<String> {
    let mut values = vec![name.to_string()];
    if name.contains('.') {
        values.push(name.replace('.', "\\"));
        values.push(name.replace('.', "::"));
    }
    values
}

fn contains_word(line: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    line.match_indices(word).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

fn is_ident(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}
