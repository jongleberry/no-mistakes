use regex::Regex;
use std::collections::BTreeMap;

pub(crate) type DeclarationLines = BTreeMap<String, u32>;
pub(crate) type DeclarationRecords = BTreeMap<(String, &'static str), u32>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ReExportAlias {
    pub absolute: bool,
    pub source_paths: Vec<std::path::PathBuf>,
    pub exported: String,
    pub original: String,
    pub source_module: Option<String>,
    pub line: u32,
}

/// Match the logical name in a use tree to the physical file selected by `#[path]`.
pub(super) fn bind_path_modules(
    file: &mut super::LangFileFacts,
    paths: &BTreeMap<String, std::collections::BTreeSet<std::path::PathBuf>>,
) {
    let prefix = file
        .module
        .as_ref()
        .map(|name| format!("{name}."))
        .unwrap_or_default();
    for export in &mut file.re_exports {
        // A leading :: selects the extern prelude, even with a same-named local mount.
        if export.absolute {
            continue;
        }
        let local = export
            .source_module
            .as_deref()
            .and_then(|name| name.strip_prefix(&prefix));
        if let Some(files) = local.and_then(|name| paths.get(name)) {
            export.source_paths.extend(files.iter().cloned());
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
