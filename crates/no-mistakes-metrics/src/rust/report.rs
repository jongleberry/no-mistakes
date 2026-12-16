use super::collect;
use crate::model::{DeclarationSpan, FunctionComplexity};

/// Complete function scores, named declaration spans, and opaque macro locations.
#[derive(Clone)]
pub struct RustComplexityReport {
    pub functions: Vec<FunctionComplexity>,
    pub declarations: Vec<DeclarationSpan>,
    pub opaque_macro_locations: Vec<(usize, usize)>,
    /// Macro invocation lines and their enclosing callable spans, when known.
    pub opaque_macro_owners: Vec<OpaqueMacroOwner>,
    /// Inclusive 1-based line spans of opaque macro invocations.
    pub opaque_macro_spans: Vec<(u32, u32)>,
}

/// The invocation line and optional enclosing callable span.
pub type OpaqueMacroOwner = (usize, Option<(u32, u32)>);

pub fn collect_rust_complexity_report(
    source: &str,
    file: &str,
) -> syn::Result<RustComplexityReport> {
    report(source, file, None)
}

/// Like [`collect_rust_complexity_report`], with the file's `path` and a
/// `read` function for `#[macro_use] mod name;` module files, so the caller's
/// source store owns every read. A module `read` cannot supply is unknown, and
/// any function that depends on it is reported unanalyzable.
pub fn collect_rust_complexity_report_at<'a>(
    source: &str,
    file: &'a str,
    path: &std::path::Path,
    read: &'a dyn Fn(&std::path::Path) -> Option<String>,
) -> syn::Result<RustComplexityReport> {
    report(source, file, Some((path, read)))
}

fn report<'a>(
    source: &str,
    file: &'a str,
    modules: Option<(&std::path::Path, super::visit::ModuleReader<'a>)>,
) -> syn::Result<RustComplexityReport> {
    let (functions, declarations, errors) = collect(&syn::parse_file(source)?, file, modules);
    let opaque_macro_owners = errors
        .iter()
        .map(|d| (d.error.span().start().line, d.owner))
        .collect();
    let mut opaque_macro_spans: Vec<_> = errors.iter().map(|d| d.span).collect();
    opaque_macro_spans.sort_unstable();
    opaque_macro_spans.dedup();
    let mut opaque_macro_locations: Vec<_> = errors
        .into_iter()
        .map(|d| {
            let start = d.error.span().start();
            (start.line, start.column + 1)
        })
        .collect();
    opaque_macro_locations.sort_unstable();
    opaque_macro_locations.dedup();
    Ok(RustComplexityReport {
        functions,
        declarations,
        opaque_macro_locations,
        opaque_macro_owners,
        opaque_macro_spans,
    })
}
