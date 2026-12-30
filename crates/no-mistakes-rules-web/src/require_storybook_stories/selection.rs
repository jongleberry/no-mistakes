use super::types::{
    component_key, is_react_source_file, source_has_required_prop, Component, GlobMatcher, Options,
};
use super::RULE_ID;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{
    has_disable_comment, has_disable_file_comment, has_disable_line_comment, relative_slash_path,
};
use no_mistakes_core::codebase::ts_symbols::ExportKind;
use std::collections::HashSet;
use std::path::Path;

pub(super) struct SelectionOptions<'a> {
    pub(super) options: &'a Options,
    pub(super) wrapped: &'a super::wrapped::WrappedComponents,
    pub(super) defer_suppression: bool,
    pub(super) demand: Option<(
        &'a super::source_failures::SourceFailures<'a>,
        &'a no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
        &'a GlobMatcher,
    )>,
}

/// `requiredProps` narrows what the other options select. Alone, it selects.
fn selects_by_props(options: &Options) -> bool {
    !options.required_props.is_empty()
        && options.include.is_empty()
        && !options.include_all_react_named_exports
        && !options.include_all_react_default_exports
}

pub(super) fn selected_components(
    root: &Path,
    project_root: &Path,
    shared: &CheckFactMap,
    selection: SelectionOptions<'_>,
    include: &GlobMatcher,
    exclude: &GlobMatcher,
    test_filter: &no_mistakes_core::codebase::testing_analysis::test_filter::TestFileFilter,
) -> (Vec<Component>, Vec<super::RuleFinding>) {
    let opts = selection.options;
    let defer_suppression = selection.defer_suppression;
    let mut components = Vec::new();
    let mut unanalyzable = Vec::new();
    let scoped_files = shared.files().iter().collect::<HashSet<_>>();
    for (path, facts) in &shared.ts {
        if !scoped_files.contains(path)
            || !path.starts_with(project_root)
            || !is_indexable(path)
            || !is_react_source_file(path)
        {
            continue;
        }
        if test_filter.is_match(root, path) {
            continue;
        }
        if opts.ignore_index_and_private_files && is_index_or_private_file(path) {
            continue;
        }
        let project_file = relative_slash_path(project_root, path);
        if exclude.is_match(&project_file) {
            continue;
        }
        let explicit = include.is_match(&project_file);
        if explicit {
            if let Some((demand, filter, allow)) = selection.demand {
                if filter.is_match(path) && !allow.is_match(&project_file) {
                    demand.require_react(path);
                }
            }
        }
        if should_skip_file(facts, opts, defer_suppression) {
            continue;
        }
        if let Some(error) = &facts.parse_error {
            // Malformed facts cannot establish exports or React component kinds.
            // Only explicit file selection proves that coverage was requested.
            let line_disabled = !defer_suppression
                && facts
                    .source
                    .as_deref()
                    .is_some_and(|source| has_disable_line_comment(source, 1, RULE_ID));
            if explicit && !line_disabled {
                unanalyzable.push(super::diagnostics::malformed_finding(
                    root,
                    path,
                    error,
                    "Selected React source",
                ));
            }
            continue;
        }
        let Some(react) = facts.react.as_ref() else {
            continue;
        };
        let declared = react.components.iter();
        let declared = declared.filter(|component| !component.returns_only_null);
        let wrapped = selection.wrapped.in_file(path).iter();
        for name in declared
            .map(|component| &component.name)
            .chain(wrapped.map(|(name, _)| name))
        {
            let include_by_kind = if selects_by_props(opts) {
                true
            } else if name == "default" {
                opts.include_all_react_default_exports
            } else {
                opts.include_all_react_named_exports
            };
            if !explicit && !include_by_kind {
                continue;
            }
            let line = export_line(facts, name).unwrap_or(1) as usize;
            if !defer_suppression && component_disabled(shared, path, line) {
                continue;
            }
            components.push(Component {
                key: component_key(&project_file, name),
                file: normalize_path(path),
                repo_file: relative_slash_path(root, path),
                project_file: project_file.clone(),
                export_name: name.clone(),
                line,
                explicit,
            });
        }
    }
    components
        .sort_by(|a, b| (&a.project_file, &a.export_name).cmp(&(&b.project_file, &b.export_name)));
    components.dedup_by_key(|c| c.key.clone());
    (components, unanalyzable)
}

fn should_skip_file(facts: &CheckFileFacts, opts: &Options, defer_suppression: bool) -> bool {
    let Some(source) = facts.source.as_deref() else {
        return false;
    };
    // Aggregate checks must retain file-disabled components until the shared
    // suppression projection records their findings in the optional audit.
    (!defer_suppression && has_disable_file_comment(source, RULE_ID))
        || (facts.parse_error.is_none()
            && !opts.required_props.is_empty()
            && !source_has_required_prop(source, opts))
}

fn is_index_or_private_file(path: &Path) -> bool {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem == "index" || stem.starts_with('_'))
}

fn export_line(facts: &CheckFileFacts, export_name: &str) -> Option<u32> {
    let symbols = facts.symbols.as_ref()?;
    symbols.exports.iter().find_map(|export| {
        if export_name == "default" {
            matches!(export.kind, ExportKind::Default).then_some(export.line)
        } else {
            (export.name == export_name && !export.is_type_only).then_some(export.line)
        }
    })
}

pub(super) fn component_disabled(shared: &CheckFactMap, file: &Path, line: usize) -> bool {
    shared
        .ts
        .get(file)
        .and_then(|facts| facts.source.as_deref())
        .is_some_and(|source| has_disable_comment(source, line as u32, RULE_ID))
}

pub(super) fn file_disabled(shared: &CheckFactMap, file: &Path) -> bool {
    shared
        .ts
        .get(file)
        .and_then(|facts| facts.source.as_deref())
        .is_some_and(|source| has_disable_file_comment(source, RULE_ID))
}

#[cfg(test)]
mod tests;
