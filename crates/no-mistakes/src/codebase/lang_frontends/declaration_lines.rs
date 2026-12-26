use regex::Regex;
use std::collections::BTreeMap;

pub(crate) type DeclarationLines = BTreeMap<String, u32>;
pub(crate) type DeclarationRecords = BTreeMap<(String, &'static str), u32>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ReExportAlias {
    pub absolute: bool,
    pub scope: Vec<String>,
    pub segments: Vec<String>,
    pub resolved: bool,
    pub source_paths: Vec<std::path::PathBuf>,
    pub exported: String,
    pub original: String,
    pub source_module: Option<String>,
    pub line: u32,
}

pub(super) fn re_exports_by_file(
    facts: &super::LangFactMap,
) -> crate::fx::FxHashMap<&std::path::Path, &[ReExportAlias]> {
    facts
        .files
        .iter()
        .filter(|(_, file)| !file.re_exports.is_empty())
        .map(|(path, file)| (path.as_path(), file.re_exports.as_slice()))
        .collect()
}

pub(super) fn apply_re_export_targets(
    facts: &mut super::LangFactMap,
    targets: BTreeMap<std::path::PathBuf, Vec<Option<Vec<std::path::PathBuf>>>>,
) {
    for (file_path, resolved) in targets {
        if let Some(file) = facts.files.get_mut(&file_path) {
            for (export, paths) in file.re_exports.iter_mut().zip(resolved) {
                if let Some(paths) = paths {
                    export.resolved = true;
                    export.source_paths = paths;
                }
            }
        }
    }
}

pub(crate) fn named_declarations(source: &str, pattern: &Regex) -> DeclarationLines {
    declaration_lines(source, declaration_matches(source, pattern))
}

pub(crate) fn declaration_matches<'a>(
    source: &'a str,
    pattern: &'a Regex,
) -> impl Iterator<Item = (String, usize)> + 'a {
    pattern.captures_iter(source).filter_map(|capture| {
        capture
            .get(1)
            .map(|name| (name.as_str().to_string(), name.start()))
    })
}

pub(crate) fn declaration_lines(
    source: &str,
    names: impl IntoIterator<Item = (String, usize)>,
) -> DeclarationLines {
    let mut names = names.into_iter().peekable();
    if names.peek().is_none() {
        return DeclarationLines::new();
    }
    let newlines: Vec<_> = source
        .match_indices('\n')
        .map(|(offset, _)| offset)
        .collect();
    let mut positions = DeclarationLines::new();
    for (name, offset) in names {
        let line = newlines.partition_point(|newline| *newline < offset) as u32 + 1;
        positions
            .entry(name)
            .and_modify(|previous| *previous = (*previous).min(line))
            .or_insert(line);
    }
    positions
}

pub(crate) fn declaration_records(
    source: &str,
    items: impl IntoIterator<Item = (String, usize, &'static str)>,
) -> DeclarationRecords {
    let mut items = items.into_iter().peekable();
    if items.peek().is_none() {
        return DeclarationRecords::new();
    }
    let newlines: Vec<_> = source
        .match_indices('\n')
        .map(|(offset, _)| offset)
        .collect();
    let mut records = DeclarationRecords::new();
    for (name, offset, kind) in items {
        let line = newlines.partition_point(|newline| *newline < offset) as u32 + 1;
        records
            .entry((name, kind))
            .and_modify(|old| *old = (*old).min(line))
            .or_insert(line);
    }
    records
}

pub(crate) fn unzip_declaration_records(
    records: DeclarationRecords,
) -> (Vec<String>, Vec<u32>, Vec<&'static str>) {
    let mut names = Vec::with_capacity(records.len());
    let mut lines = Vec::with_capacity(records.len());
    let mut kinds = Vec::with_capacity(records.len());
    for ((name, kind), line) in records {
        names.push(name);
        lines.push(line);
        kinds.push(kind);
    }
    (names, lines, kinds)
}
