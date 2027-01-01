use super::{csharp, swift, Suppression};
use no_mistakes_core::codebase::{analysis_session::AnalysisSession, ts_source::SourceStore};
use no_mistakes_rule_kernel::syntax::has_syntax_error;
use std::path::Path;

mod directives;

#[derive(Clone, Copy)]
enum Language {
    Go,
    Python,
}

fn language(path: &Path) -> Option<Language> {
    match path.extension()?.to_str()? {
        "go" => Some(Language::Go),
        "py" | "pyi" => Some(Language::Python),
        _ => None,
    }
}

pub(crate) fn is_supported_source(path: &Path) -> bool {
    no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
        || csharp::is_csharp_source(path)
        || swift::is_swift_source(path)
        || language(path).is_some()
}

pub(super) fn enabled(path: &Path, options: &super::options::Options) -> bool {
    match language(path) {
        Some(Language::Go) => options.enabled("nolint") || options.enabled("lint:ignore"),
        Some(Language::Python) => {
            options.enabled("noqa")
                || options.enabled("ruff: noqa")
                || options.enabled("type: ignore")
        }
        None => true,
    }
}

pub fn collect_non_ts_opaque(
    session: &AnalysisSession,
    path: &Path,
    source: &str,
    attributes: bool,
) -> (Box<dyn std::any::Any + Send + Sync>, Option<String>) {
    let (items, error) = if csharp::is_csharp_source(path) {
        csharp::collect_selected(source, attributes)
    } else if swift::is_swift_source(path) {
        swift::collect(source)
    } else if let Some(lang) = language(path) {
        let store = session.source_store_for_path(path);
        let result = match lang {
            Language::Go => go(&store, path, source),
            Language::Python => python(&store, path, source),
        };
        match result {
            Ok(items) => (items, None),
            Err(error) => (Vec::new(), Some(error)),
        }
    } else {
        (Vec::new(), None)
    };
    (Box::new(items), error)
}

fn python(store: &SourceStore, path: &Path, source: &str) -> Result<Vec<Suppression>, String> {
    let comments = store.python_comments(path, source)?;
    let mut out = Vec::new();
    // Ruff ranges refer to the original bytes, including a leading BOM.
    let mut offset = source.len() - source.trim_start_matches('\u{feff}').len();
    let mut line = 1;
    for range in comments.iter().copied() {
        let start = usize::from(range.start());
        let prefix = &source[offset..start];
        // Python treats CR, LF and CRLF as one physical line break each.
        line += prefix.matches(['\r', '\n']).count() - prefix.matches("\r\n").count();
        offset = start;
        let own_line = prefix
            .rsplit(['\r', '\n'])
            .next()
            .unwrap_or_default()
            .trim()
            .is_empty();
        out.extend(directives::python(&source[range], line, own_line));
    }
    Ok(out)
}

fn go(store: &SourceStore, path: &Path, source: &str) -> Result<Vec<Suppression>, String> {
    let tree = store
        .go_tree(path, source)
        .filter(|tree| !has_syntax_error(tree.root_node()))
        .ok_or_else(|| "failed to parse Go file".to_string())?;
    let mut stack = vec![tree.root_node()];
    let mut out = Vec::new();
    while let Some(node) = stack.pop() {
        if node.kind() == "comment" {
            let line = node.start_position().row + 1;
            if let Some(item) = directives::go(&source[node.byte_range()], line) {
                out.push(item);
            }
        } else {
            stack.extend(node.named_children(&mut node.walk()));
        }
    }
    Ok(out)
}
