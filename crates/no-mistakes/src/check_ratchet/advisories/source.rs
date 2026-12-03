use crate::codebase::ts_source::SourceStore;
use std::{collections::BTreeMap, path::Path, sync::Arc};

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
    files: &'a mut BTreeMap<String, Lines>,
    sources: &SourceStore,
    root: &Path,
    file: &str,
    line: usize,
) -> (&'a str, Option<(u32, u32)>) {
    let file = files.entry(file.to_owned()).or_insert_with(|| {
        let Some(path) = sources.validated_regular_path(root, &root.join(file)) else {
            return Lines::default();
        };
        let Ok(source) = sources.read_source_path(&path) else {
            return Lines::default();
        };
        let starts = std::iter::once(0)
            .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|offset| offset + 1))
            .collect();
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
#[cfg(unix)]
mod tests;
