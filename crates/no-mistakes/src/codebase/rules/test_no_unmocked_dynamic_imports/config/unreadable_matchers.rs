//! Jest matchers that are written but that the rule cannot read.

mod readers;

use super::discovery::{ConfigFile, Runner};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectProperty};
use oxc_ast_visit::{walk, Visit};
use std::path::Path;

/// One finding for each Jest config that an entry reads, at its first matcher
/// that is not a literal pattern or a list of literal patterns.
pub(super) fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    config_files: &[ConfigFile],
    visible_files: &crate::fx::PathSet,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for file in config_files.iter().filter(|file| file.runner == Runner::Jest) {
        let Some((key, line)) =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path)
                .and_then(|source| first_unreadable(&file.path, &source))
        else {
            continue;
        };
        let has_setups = || {
            super::setup_files_from_configs_inner(
                root,
                vec![file.path.clone()],
                Some(visible_files),
                Some(sources),
            )
            .map(|files| !files.is_empty())
        };
        if let Some(lost) = readers::lost(root, config, &file.path, has_setups)? {
            findings.push(finding(root, &file.path, (key, line), lost));
        }
    }
    Ok(findings)
}

/// A config that does not parse as a program, such as JSON, holds no computed
/// values.
fn first_unreadable(path: &Path, source: &str) -> Option<(&'static str, usize)> {
    crate::ast::with_program(path, source, |program, source| {
        let mut matchers = Matchers {
            source,
            first: None,
        };
        matchers.visit_program(program);
        matchers.first
    })
    .ok()?
}

struct Matchers<'s> {
    source: &'s str,
    first: Option<(&'static str, usize)>,
}

impl<'a> Visit<'a> for Matchers<'_> {
    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        let name = property.key.static_name();
        let key = ["testMatch", "testRegex"]
            .into_iter()
            .find(|key| name.as_ref().is_some_and(|name| name == key));
        if let Some(key) = key.filter(|key| !is_readable(key, &property.value)) {
            self.first
                .get_or_insert((key, line_number(self.source, property.span.start)));
        }
        walk::walk_object_property(self, property);
    }
}

/// `testRegex` also takes a regular expression literal.
fn is_readable(key: &str, value: &Expression<'_>) -> bool {
    let is_pattern = |value: &Expression<'_>| match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(_) => true,
        Expression::RegExpLiteral(_) => key == "testRegex",
        _ => false,
    };
    match unwrap_ts_wrappers(value) {
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|element| element.as_expression().is_some_and(&is_pattern)),
        value => is_pattern(value),
    }
}

fn finding(root: &Path, file: &Path, at: (&str, usize), lost: &str) -> RuleFinding {
    let (key, line) = at;
    let rel = crate::codebase::ts_source::relative_slash_path(root, file);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel.clone(),
        line,
        message: format!(
            "{rel}:{line}: Jest `{key}` is unanalyzable, so {lost}; write the patterns as a literal list"
        ),
        import: None,
        target: Some(key.to_string()),
    }
}

#[cfg(test)]
mod tests;
