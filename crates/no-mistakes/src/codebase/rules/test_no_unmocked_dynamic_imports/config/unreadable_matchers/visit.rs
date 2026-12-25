//! Reads a Jest config for the matchers that the rule's text reader misses.

use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use oxc_ast::ast::{
    AssignmentExpression, Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind,
};
use oxc_ast_visit::{walk, Visit};
use std::path::{Path, PathBuf};

/// A config that does not parse as a program, such as JSON, holds no computed
/// values.
pub(super) fn unreadable(path: &Path, source: &str) -> Vec<Matcher> {
    crate::ast::with_program(path, source, |program, source| {
        let mut matchers = Matchers {
            source,
            root_dirs: Vec::new(),
            inline_projects: Default::default(),
            names_root_dir: false,
            found: Vec::new(),
        };
        matchers.visit_program(program);
        matchers.finish()
    })
    .unwrap_or_default()
}

#[derive(Debug, PartialEq)]
pub(super) struct Matcher {
    pub(super) key: &'static str,
    pub(super) line: usize,
    /// Whether it is written as `config.testMatch = value`.
    assigned: bool,
    /// The `rootDir` of each object around the matcher, the outermost first.
    /// `None` when one of them cannot be read.
    root_dirs: Option<Vec<String>>,
}

impl Matcher {
    /// The folder that the matcher applies to, if it is known. Without a
    /// `rootDir` that is the folder of the config. As in the test planner,
    /// `<rootDir>` is that folder too, also in an inline project.
    pub(super) fn folder(&self, config_folder: &Path) -> Option<PathBuf> {
        let root_dirs = self.root_dirs.as_ref()?;
        let folder = config_folder.to_path_buf();
        Some(root_dirs.iter().fold(folder, |base, dir| {
            let from_config = dir.starts_with("<rootDir>");
            let base = if from_config { config_folder } else { &base };
            super::super::resolve_setup_file(base, dir)
        }))
    }
}

struct Matchers<'s> {
    source: &'s str,
    root_dirs: Vec<Option<String>>,
    /// Where each object in a `projects` list starts.
    inline_projects: crate::fx::FxHashSet<u32>,
    names_root_dir: bool,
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
            self.names_root_dir = true;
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
        let key = matcher_key(|key| name.as_ref().is_some_and(|name| name == key));
        if let Some(key) = key.filter(|key| !is_readable(key, &property.value)) {
            self.note(key, property.span.start, false);
        }
        walk::walk_object_property(self, property);
    }

    /// The rule reads `key: value` only, so an assigned literal is missed too.
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        let member = assignment.left.as_member_expression();
        let name = member.and_then(|member| member.static_property_name());
        if let Some(name) = name {
            self.names_root_dir |= name == "rootDir";
            if let Some(key) = matcher_key(|key| name == key) {
                self.note(key, assignment.span.start, true);
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }
}

impl Matchers<'_> {
    fn note(&mut self, key: &'static str, start: u32, assigned: bool) {
        self.found.push(Matcher {
            key,
            line: line_number(self.source, start),
            assigned,
            root_dirs: self.root_dirs.iter().cloned().collect(),
        });
    }

    /// An assignment does not show which `rootDir` of the file goes with it.
    fn finish(mut self) -> Vec<Matcher> {
        if self.names_root_dir {
            for matcher in self.found.iter_mut().filter(|matcher| matcher.assigned) {
                matcher.root_dirs = None;
            }
        }
        self.found
    }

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

fn matcher_key(is_name: impl Fn(&str) -> bool) -> Option<&'static str> {
    ["testMatch", "testRegex"].into_iter().find(|key| is_name(key))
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
            .all(|element| element.as_expression().is_some_and(is_pattern)),
        value => is_pattern(value),
    }
}

#[cfg(test)]
mod tests;
