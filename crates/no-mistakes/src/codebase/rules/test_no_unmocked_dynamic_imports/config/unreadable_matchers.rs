//! Jest matchers that are written but that the rule cannot read.

mod readers;

use super::discovery::{ConfigFile, Runner};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind};
use oxc_ast_visit::{walk, Visit};
use std::path::{Path, PathBuf};

/// One finding for each Jest config that an entry reads, at its first
/// matcher that is not a literal pattern or a list of literal patterns. `check`
/// runs each entry by itself and merges equal findings, so one config has two
/// only where entries lose different things.
pub(super) fn findings(
    root: &Path,
    config: &NoMistakesConfig,
    config_files: &[ConfigFile],
    visible_files: &crate::fx::PathSet,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for file in config_files.iter().filter(|file| file.runner == Runner::Jest) {
        let matchers = no_mistakes_rule_kernel::source_access::read_language_source(
            sources, &file.path,
        )
        .map(|source| unreadable(&file.path, &source))
        .unwrap_or_default();
        for matcher in matchers {
            let has_setups = || {
                super::setup_files_from_configs_inner(
                    root,
                    vec![file.path.clone()],
                    Some(visible_files),
                    Some(sources),
                )
                .map(|files| !files.is_empty())
            };
            let folder = matcher.folder(file.path.parent().unwrap_or(root));
            if let Some(lost) = readers::lost(root, config, folder.as_deref(), has_setups)? {
                let at = (matcher.key, matcher.line);
                findings.push(finding(root, &file.path, at, lost));
                break;
            }
        }
    }
    Ok(findings)
}

/// A config that does not parse as a program, such as JSON, holds no computed
/// values.
fn unreadable(path: &Path, source: &str) -> Vec<Matcher> {
    crate::ast::with_program(path, source, |program, source| {
        let mut matchers = Matchers {
            source,
            root_dirs: Vec::new(),
            inline_projects: Default::default(),
            found: Vec::new(),
        };
        matchers.visit_program(program);
        matchers.found
    })
    .unwrap_or_default()
}

#[derive(Debug, PartialEq)]
struct Matcher {
    key: &'static str,
    line: usize,
    /// The `rootDir` of each object around the matcher, the outermost first.
    /// `None` when one of them cannot be read.
    root_dirs: Option<Vec<String>>,
}

impl Matcher {
    /// The folder that the matcher applies to, if it is known. Without a
    /// `rootDir` that is the folder of the config. As in the test planner,
    /// `<rootDir>` is that folder too, also in an inline project.
    fn folder(&self, config_folder: &Path) -> Option<PathBuf> {
        let root_dirs = self.root_dirs.as_ref()?;
        let folder = config_folder.to_path_buf();
        Some(root_dirs.iter().fold(folder, |base, dir| {
            let from_config = dir.starts_with("<rootDir>");
            let base = if from_config { config_folder } else { &base };
            super::resolve_setup_file(base, dir)
        }))
    }
}

struct Matchers<'s> {
    source: &'s str,
    root_dirs: Vec<Option<String>>,
    /// Where each object in a `projects` list starts.
    inline_projects: crate::fx::FxHashSet<u32>,
    found: Vec<Matcher>,
}

impl<'a> Visit<'a> for Matchers<'_> {
    fn visit_object_expression(&mut self, object: &ObjectExpression<'a>) {
        let depth = self.root_dirs.len();
        let mut written = object.properties.iter().filter_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => Some(property),
            ObjectPropertyKind::MethodProperty(_) | ObjectPropertyKind::SpreadProperty(_) => None,
        });
        let root_dir = written
            .rfind(|property| property.key.static_name().is_some_and(|key| key == "rootDir"));
        if let Some(property) = root_dir {
            self.root_dirs.push(match unwrap_ts_wrappers(&property.value) {
                Expression::StringLiteral(literal) => literal.value.as_str().map(str::to_owned),
                _ => None,
            });
        } else if self.inline_projects.contains(&object.span.start) {
            self.root_dirs.push(Some("<rootDir>".to_owned()));
        }
        walk::walk_object_expression(self, object);
        self.root_dirs.truncate(depth);
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        let name = property.key.static_name();
        if name.as_ref().is_some_and(|name| name == "projects") {
            self.note_inline_projects(&property.value);
        }
        let key = ["testMatch", "testRegex"]
            .into_iter()
            .find(|key| name.as_ref().is_some_and(|name| name == key));
        if let Some(key) = key.filter(|key| !is_readable(key, &property.value)) {
            self.found.push(Matcher {
                key,
                line: line_number(self.source, property.span.start),
                root_dirs: self.root_dirs.iter().cloned().collect(),
            });
        }
        walk::walk_object_property(self, property);
    }
}

impl Matchers<'_> {
    fn note_inline_projects(&mut self, value: &Expression<'_>) {
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(value) else {
            return;
        };
        for element in array.elements.iter().filter_map(|item| item.as_expression()) {
            if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(element) {
                self.inline_projects.insert(object.span.start);
            }
        }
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
