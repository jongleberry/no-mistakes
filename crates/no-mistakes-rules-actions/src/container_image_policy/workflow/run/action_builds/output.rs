//! Whether a build-push action writes its tags to Docker's local store.

use super::ActionBuildOutput;
use crate::yaml_document::Document;

pub(super) fn local_output(document: &Document, step: usize) -> Option<ActionBuildOutput> {
    let with = document.field(step, "with")?;
    let mut local = false;
    let mut uncertain = false;
    if let Some(load) = document.field(with, "load") {
        match document.scalar_or_primitive(load).map(str::trim) {
            Some(value) if value.eq_ignore_ascii_case("true") => local = true,
            Some(value) if value.eq_ignore_ascii_case("false") => {}
            Some(_) | None => uncertain = true,
        }
    }
    if let Some(outputs) = document.field(with, "outputs") {
        match document.scalar_or_primitive(outputs) {
            Some(value) if !value.contains("${{") => match docker_output(value) {
                Output::Local => local = true,
                Output::Other => {}
                Output::Unknown => uncertain = true,
            },
            Some(_) | None => uncertain = true,
        }
    }
    if local {
        Some(ActionBuildOutput::Build)
    } else {
        uncertain.then_some(ActionBuildOutput::Uncertain)
    }
}

enum Output {
    Local,
    Other,
    Unknown,
}

fn docker_output(value: &str) -> Output {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(value.as_bytes());
    let mut output = Output::Other;
    for record in reader.records().filter_map(Result::ok) {
        let fields: Vec<_> = record.iter().map(str::trim).collect();
        let Some(kind) = fields.iter().find_map(|field| field.strip_prefix("type=")) else {
            output = Output::Unknown;
            continue;
        };
        match kind {
            "docker" if fields.iter().any(|field| field.starts_with("dest=")) => {}
            "docker" if fields.iter().any(|field| field.starts_with("context=")) => {
                output = Output::Unknown;
            }
            "docker" => return Output::Local,
            "cacheonly" | "local" | "oci" | "registry" | "tar" => {}
            _ => output = Output::Unknown,
        }
    }
    output
}
