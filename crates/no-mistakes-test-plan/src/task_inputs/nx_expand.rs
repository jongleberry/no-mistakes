//! Expands a list of Nx inputs into this project's filesets and the inputs of other projects.

use super::nx_cross::{CrossInput, DepInput};
use super::nx_fileset::{expand_nx_fileset, NxEntry, NxProject};
use super::patterns::split_entry;
use super::unanalyzable_warning;
use no_mistakes_core::tests::Warning;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Expansion<'a> {
    named_inputs: &'a BTreeMap<String, Vec<Value>>,
    project: &'a NxProject<'a>,
    pub(super) file: &'a str,
    warnings: &'a mut Vec<Warning>,
    /// The named inputs being expanded.
    visited: BTreeSet<String>,
    pub(super) entries: Vec<NxEntry>,
    pub(super) cross: Vec<CrossInput>,
}

/// Nx's old `projects` values for the project itself and its dependencies.
pub(super) fn is_legacy_word(pattern: &str) -> bool {
    matches!(
        pattern,
        "self" | "dependencies" | "{self}" | "{dependencies}"
    )
}

impl<'a> Expansion<'a> {
    pub(super) fn new(
        named_inputs: &'a BTreeMap<String, Vec<Value>>,
        project: &'a NxProject<'a>,
        file: &'a str,
        warnings: &'a mut Vec<Warning>,
    ) -> Self {
        Self {
            named_inputs,
            project,
            file,
            warnings,
            visited: BTreeSet::new(),
            entries: Vec::new(),
            cross: Vec::new(),
        }
    }

    pub(super) fn list(&mut self, items: &[Value]) {
        for item in items {
            match item {
                Value::String(text) => self.string(text),
                Value::Object(map) => self.object(map),
                _ => self.warn(format!(
                    "unsupported Nx input entry `{item}` in `{}`",
                    self.file
                )),
            }
        }
    }

    pub(super) fn string(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.starts_with('^') {
            return self.caret(raw);
        }
        let named_inputs = self.named_inputs;
        if let Some(entries) = named_inputs.get(trimmed) {
            if !self.visited.insert(trimmed.to_string()) {
                self.warn(format!(
                    "cyclic Nx namedInput `{trimmed}` in `{}`",
                    self.file
                ));
                return;
            }
            self.list(entries);
            self.visited.remove(trimmed);
            return;
        }
        // `default` is every project file unless the workspace redefines it.
        let fileset = if trimmed == "default" {
            "{projectRoot}/**/*"
        } else {
            raw
        };
        self.fileset(fileset);
    }

    pub(super) fn fileset(&mut self, fileset: &str) {
        let entry = expand_nx_fileset(fileset, self.project, self.file, self.warnings);
        self.entries.extend(entry);
    }

    /// `^name` or `^{projectRoot}/…`, read in every dependency.
    fn caret(&mut self, raw: &str) {
        let Some((_, body)) = split_entry(raw, self.file, self.warnings) else {
            return;
        };
        let rest = body.strip_prefix('^').unwrap_or(body);
        let fileset = rest.starts_with("{projectRoot}") || rest.starts_with("{workspaceRoot}");
        self.other_project(CrossInput::Dependencies(if fileset {
            DepInput::Fileset(rest.to_string())
        } else {
            DepInput::Named(rest.to_string())
        }));
    }

    pub(super) fn other_project(&mut self, input: CrossInput) {
        if self.visited.is_empty() {
            self.cross.push(input);
        } else {
            self.unresolved("Nx does not read other projects from inside a named input");
        }
    }

    pub(super) fn unresolved(&mut self, why: &str) {
        self.warn(format!("{why} in `{}`; selecting every file", self.file));
        self.cross.push(CrossInput::Unresolved);
    }

    pub(super) fn warn(&mut self, message: String) {
        self.warnings.push(unanalyzable_warning(self.file, message));
    }
}
