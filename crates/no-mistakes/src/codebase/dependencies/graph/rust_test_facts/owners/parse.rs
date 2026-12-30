use super::syntax;
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

pub(in super::super) fn parse(file: &Path, sources: &SourceStore) -> Option<syntax::Parsed> {
    if let Some(parsed) = sources.take_rust_projection(file) {
        return parsed.map(|projection| projection.0);
    }
    let source = read_or_record(file, SourceLanguage::Rust, sources)?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(file, error.span().start().line);
    }
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(file, syntax.as_ref());
    }
    syntax.ok().as_ref().map(syntax::project)
}
