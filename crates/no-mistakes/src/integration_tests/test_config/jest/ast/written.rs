//! What a whole config file says. Rules read it when the config is only partly read, such
//! as an async function with several statements or `mergeConfig(base, {...})`. Test plans
//! do not, because an object in the file need not be part of the config.

mod merged;
pub(super) use merged::merges_objects;

use super::spreads::Scope;
use super::{apply_property, assignments, shared, JestRawOptions};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::runner_config::without_jest_gaps;
use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;
use crate::integration_tests::test_config::jest::materialize::resolve_effective_root_dir;
use crate::integration_tests::types::UnreadJestReason;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectProperty, Program};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// The options that decide which tests are judged, and with which mocks.
const KEYS: [&str; 5] = [
    "testMatch",
    "testRegex",
    "rootDir",
    "setupFiles",
    "setupFilesAfterEnv",
];

/// The options of every object in the file, added to those that were `read`, which can come
/// from an import. Without a `rootDir`, Jest uses the folder of the config, and two different
/// ones do not show which applies. `roots` can be in the part that is not read.
pub(super) fn options(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    read: &JestRawOptions,
) -> Result<JestRawOptions> {
    let mut all = read.clone();
    if let Some(patterns) = all.test_match.take().filter(|list| !list.is_empty()) {
        all.written_test_matches.push(patterns);
    }
    // What a spread in this file may set is in `partly_read`.
    all.setup_files
        .retain(|setup| setup.specifier.is_some() || setup.declaration_path != scope.path);
    all.add(without_jest_gaps(|| {
        collect(program, names, bindings, source, scope)
    })?);
    if all.written_test_matches.len() == 1 {
        all.test_match = all.written_test_matches.pop();
    }
    all.test_path_ignore_patterns = None;
    all.roots = None;
    all.roots_unread = true;
    Ok(all)
}

fn collect(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<JestRawOptions> {
    let mut written = Written {
        bindings,
        source,
        scope,
        options: JestRawOptions::default(),
        root_dir_line: None,
        lacking_spans: Vec::new(),
        result: Ok(()),
    };
    written.visit_program(program);
    written.result?;
    let merged_spans = merged::spans(program, names, bindings);
    let lacks_root_dir = written
        .lacking_spans
        .iter()
        .any(|span| !merged_spans.contains(span));
    let mut options = written.options;
    if let (Some(line), true) = (written.root_dir_line, lacks_root_dir) {
        if options.unread.iter().all(|unread| unread.key != "rootDir") {
            options.set_unread_with_reason(
                "rootDir",
                Some((scope.path, line)),
                UnreadJestReason::MultipleFolders,
            );
        }
    }
    assignments::apply(program, names, bindings, source, scope, &mut options)?;
    if let Some(patterns) = options.test_match.take().filter(|list| !list.is_empty()) {
        options.written_test_matches.push(patterns);
    }
    Ok(options)
}

struct Written<'n, 'b> {
    bindings: &'n BTreeMap<String, &'b Expression<'b>>,
    source: &'n str,
    scope: &'n Scope<'n>,
    options: JestRawOptions,
    /// The first `rootDir` that is another folder than that of the config.
    root_dir_line: Option<u32>,
    /// Objects with rule options and no `rootDir` or spread (which may supply one).
    lacking_spans: Vec<u32>,
    result: Result<()>,
}

impl<'a> Visit<'a> for Written<'_, '_> {
    fn visit_object_expression(&mut self, object: &ObjectExpression<'a>) {
        let has_spread = object
            .properties
            .iter()
            .any(|property| property.is_spread());
        let keys = object
            .properties
            .iter()
            .filter_map(|property| property.as_property())
            .filter_map(|property| shared::property_key_name(&property.key))
            .filter(|key| KEYS.contains(&key.as_str()))
            .collect::<Vec<_>>();
        if !has_spread && !keys.is_empty() && keys.iter().all(|key| key != "rootDir") {
            self.lacking_spans.push(object.span.start);
        }
        walk::walk_object_expression(self, object);
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        let key = shared::property_key_name(&property.key);
        // Settings of other tools, such as the `tsconfig` of ts-jest with its own `rootDir`.
        if matches!(key.as_deref(), Some("transform" | "globals")) {
            return;
        }
        if let Some(key) = key.filter(|key| KEYS.contains(&key.as_str())) {
            let mut one = JestRawOptions::default();
            let value = shared::expression_value(&property.value, self.bindings);
            let applied = apply_property(
                &key,
                value,
                self.bindings,
                self.source,
                self.scope,
                &mut one,
            );
            match applied {
                Ok(()) => self.add(one, property.span.start),
                Err(error) => self.result = Err(error),
            }
        }
        walk::walk_object_property(self, property);
    }
}

impl Written<'_, '_> {
    fn add(&mut self, mut one: JestRawOptions, start: u32) {
        // In an inline project, `<rootDir>` is the folder of the config.
        let folder = self.scope.path.parent().unwrap_or(self.scope.path);
        one.root_dir = one
            .root_dir
            .map(|raw| expand_root_dir_in_value(&raw, folder));
        let line = crate::codebase::ts_source::line_number(self.source, start) as u32;
        let other = one.root_dir.as_deref().is_some_and(|new| {
            resolve_effective_root_dir(folder, Some(new)) != normalize_path(folder)
        });
        if other {
            self.root_dir_line.get_or_insert(line);
        }
        let conflicts = |old: &String| one.root_dir.as_ref().is_some_and(|new| new != old);
        if self.options.root_dir.as_ref().is_some_and(conflicts) {
            self.options.set_unread_with_reason(
                "rootDir",
                Some((self.scope.path, line)),
                UnreadJestReason::MultipleFolders,
            );
        }
        if let Some(patterns) = one.test_match.take().filter(|list| !list.is_empty()) {
            self.options.written_test_matches.push(patterns);
        }
        self.options.add(one);
    }
}
