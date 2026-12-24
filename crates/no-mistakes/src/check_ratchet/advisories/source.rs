use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(in crate::check_ratchet) fn without_line_directive(source: &str) -> &str {
    let Some((before, _)) = source.rsplit_once("no-mistakes-disable-line") else {
        return source;
    };
    let before = before.trim_end();
    ["<!--", "//", "/*", "--", "#"]
        .iter()
        .find_map(|opener| before.strip_suffix(opener))
        .unwrap_or(source)
}

#[derive(Default)]
pub(in crate::check_ratchet) struct Lines {
    source: Arc<str>,
    starts: Vec<usize>,
}

pub(in crate::check_ratchet) fn line_at<'a>(
    files: &'a mut BTreeMap<(PathBuf, bool), Lines>,
    sources: &SourceStore,
    root: &Path,
    (file, line, rule): (&str, usize, &str),
) -> (&'a str, Option<(u32, u32)>) {
    let javascript = rule == crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
    let path = crate::config::resolve(root, Path::new(file));
    let file = files.entry((path.clone(), javascript)).or_insert_with(|| {
        let Some(source) = sources
            .guarded_regular_path(root, &path)
            .and_then(|path| reread_source(sources, &path))
        else {
            return Lines::default();
        };
        let mut starts = vec![0];
        if javascript {
            starts.extend(crate::text::js_line_breaks(&source).map(|(_, end)| end));
        } else {
            starts.extend(memchr::memchr_iter(b'\n', source.as_bytes()).map(|offset| offset + 1));
        }
        Lines { source, starts }
    });
    let Some(start) = line.checked_sub(1).and_then(|index| file.starts.get(index)) else {
        return ("", None);
    };
    let end = file.starts.get(line).copied().unwrap_or(file.source.len());
    (
        file.source[*start..end].trim(),
        Some((*start as u32, end as u32)),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
