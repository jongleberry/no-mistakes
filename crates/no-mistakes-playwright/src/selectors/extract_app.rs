use super::jsx_resolve::{app_selector_values, SelectorContext};
use super::scoped_defaults::collect_scoped_static_identifier_defaults;
use super::types::{AppSelector, SelectorRegexes};
use super::values::{FileValues, ImportSource};
use super::HTML_ID_ATTRIBUTE;
use crate::ast;
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use no_mistakes_ts_analysis::source_access::{read_prepared_or_open, SourceAccess};
use rayon::prelude::*;
use std::collections::BTreeSet;

pub fn collect_app_selectors_from_candidates(
    candidates: Vec<PathBuf>,
    attributes: &[String],
    sources: Option<&dyn SourceAccess>,
) -> Result<Vec<AppSelector>> {
    use super::is_source_file;
    let component_attributes = BTreeMap::new();
    let visible_files = candidates
        .iter()
        .map(|path| no_mistakes_ts_facts::path_norm::normalize_path(path))
        .collect::<no_mistakes_ts_facts::fx::PathSet>();
    let regexes = super::regex_mod::compile_selector_regexes(attributes, &component_attributes);

    let selectors: BTreeSet<AppSelector> = candidates
        .into_par_iter()
        .filter_map(|path| {
            if !is_source_file(&path) {
                return None;
            }
            Some(
                read_prepared_or_open(sources, &path)
                    .map_err(|error| anyhow::anyhow!("{error}"))
                    .and_then(|source| {
                        extract_app_selectors_with_regexes_from_visible(
                            &path,
                            &source,
                            &regexes,
                            &visible_files,
                            sources,
                        )
                    }),
            )
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    Ok(selectors.into_iter().collect())
}

pub fn extract_app_selectors(
    path: &Path,
    source: &str,
    attributes: &[String],
    component_attributes: &BTreeMap<String, String>,
) -> Result<Vec<AppSelector>> {
    use super::regex_mod::compile_selector_regexes;
    let regexes = compile_selector_regexes(attributes, component_attributes);
    extract_app_selectors_with_regexes(path, source, &regexes)
}

pub fn extract_app_selectors_with_regexes(
    path: &Path,
    source: &str,
    regexes: &SelectorRegexes,
) -> anyhow::Result<Vec<AppSelector>> {
    extract_app_selectors_with_regexes_inner(path, source, regexes, None, None)
}

pub fn extract_app_selectors_with_regexes_from_visible(
    path: &Path,
    source: &str,
    regexes: &SelectorRegexes,
    visible_files: &no_mistakes_ts_facts::fx::PathSet,
    sources: Option<&dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
) -> anyhow::Result<Vec<AppSelector>> {
    extract_app_selectors_with_regexes_inner(path, source, regexes, Some(visible_files), sources)
}

fn extract_app_selectors_with_regexes_inner(
    path: &Path,
    source: &str,
    regexes: &SelectorRegexes,
    visible_files: Option<&no_mistakes_ts_facts::fx::PathSet>,
    sources: Option<&dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
) -> anyhow::Result<Vec<AppSelector>> {
    ast::with_program(path, source, |program, source| {
        extract_app_selectors_from_program(
            source,
            &FileValues::new(path, program),
            regexes,
            ImportSource {
                file: path,
                visible_files,
                sources,
                defer: false,
            },
            true,
        )
    })
}

/// `values` is shared by every selector configuration and the export facts of
/// one file, so its symbols are built at most once.
pub fn extract_app_selectors_from_program_from_visible_deferred(
    path: &Path,
    source: &str,
    values: &FileValues<'_>,
    regexes: &SelectorRegexes,
    visible_files: &no_mistakes_ts_facts::fx::PathSet,
    recover_dynamic: bool,
) -> Vec<AppSelector> {
    extract_app_selectors_from_program(
        source,
        values,
        regexes,
        ImportSource {
            file: path,
            visible_files: Some(visible_files),
            sources: None,
            defer: true,
        },
        recover_dynamic,
    )
}

fn extract_app_selectors_from_program(
    source: &str,
    values: &FileValues<'_>,
    regexes: &SelectorRegexes,
    imports: ImportSource<'_>,
    recover_dynamic: bool,
) -> Vec<AppSelector> {
    let defaults = collect_scoped_static_identifier_defaults(values.program);
    let mut visitor = AppSelectorVisitor {
        path: imports.file,
        attributes: &regexes.app_attributes,
        component_attributes: &regexes.component_attributes,
        html_ids: regexes.html_ids,
        context: SelectorContext {
            source,
            values,
            defaults: &defaults,
            imports,
            recover_dynamic,
        },
        selectors: Vec::new(),
    };
    visitor.visit_program(values.program);
    visitor.selectors
}

include!("extract_app_visitor.rs");

#[cfg(test)]
mod tests;
