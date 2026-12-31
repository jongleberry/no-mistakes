use super::{add, controller_resource, yaml as serde_yaml_fallback, Load};
use crate::codebase::lang_frontends::LangFileFacts;
use crate::codebase::yaml_document::{Document, SingleDocumentError};
use serde_yaml::Value;
use std::path::Path;

pub(super) fn yaml_source(
    source: &str,
    root: &Path,
    dir: &Path,
    file: &mut LangFileFacts,
    loads: &mut Vec<Load>,
) {
    let source = source.trim_start_matches('\u{feff}');
    match Document::parse_single_with_scalars(source) {
        Ok(document) => yaml(&document, root, dir, loads),
        Err(positional_error) => match serde_yaml::from_str::<Value>(source) {
            Ok(data) => serde_yaml_fallback(&data, root, dir, loads),
            Err(err) => {
                let positional_line = match positional_error {
                    SingleDocumentError::MultipleDocuments(line) => line,
                    error => error.syntax_line(),
                };
                let line = err
                    .location()
                    .map_or(positional_line, |location| location.line());
                file.route_diagnostics.push((
                    line,
                    format!("Cannot parse Symfony routes YAML file: {err}"),
                ));
                loads.push(Load::fallback(&file.path, root, line));
            }
        },
    }
}

#[cfg(test)]
pub(super) fn parse(source: &str) -> Result<Document, SingleDocumentError> {
    if source.trim().is_empty() {
        return Ok(Document::empty());
    }
    Document::parse_single_with_scalars(source)
}

pub(super) fn yaml(document: &Document, root: &Path, dir: &Path, loads: &mut Vec<Load>) {
    for &root_id in document.roots() {
        entries(document, root_id, root, dir, loads);
    }
}

fn field(document: &Document, id: usize, name: &str) -> Option<usize> {
    document.field_pair_merged(id, name).map(|(_, value)| value)
}

fn entries(document: &Document, id: usize, root: &Path, dir: &Path, loads: &mut Vec<Load>) {
    let Some(children) = document.mapping(id) else {
        return;
    };
    for pair in children.chunks_exact(2) {
        let [name, row] = pair else { continue };
        if document
            .key(*name)
            .is_some_and(|key| key.starts_with("when@"))
        {
            entries(document, *row, root, dir, loads);
            continue;
        }
        let Some(resource) = field(document, *row, "resource") else {
            continue;
        };
        let raw = if document.mapping(resource).is_some() {
            document
                .field_pair_merged(resource, "path")
                .map(|(_, path)| path)
                .and_then(|path| document.scalar(path))
        } else {
            document.scalar(resource)
        };
        let kind = field(document, *row, "type").and_then(|kind| document.scalar(kind));
        if !controller_resource(raw, kind) {
            continue;
        }
        let prefix = match field(document, *row, "prefix") {
            Some(prefix) => document.scalar(prefix),
            None => Some(""),
        };
        let excluded = field(document, *row, "exclude").is_some();
        add(
            root,
            dir,
            raw,
            prefix,
            excluded,
            document.nodes[*name].line,
            loads,
        );
    }
}
