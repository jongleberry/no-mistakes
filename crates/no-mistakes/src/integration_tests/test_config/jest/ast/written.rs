//! What a whole config file says. Rules read it when the config is only partly read, such
//! as an async function with several statements or `mergeConfig(base, {...})`. Test plans
//! do not, because an object in the file need not be part of the config.

use super::spreads::Scope;
use super::{apply_property, assignments, factory, shared, unwrap_ts_wrappers, JestRawOptions};
use crate::integration_tests::runner_config::without_jest_gaps;
use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectProperty, Program};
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

/// Whether the config is exported from a call with several objects, such as
/// `mergeConfig(base, {...})`. No single one of them is the config then.
pub(super) fn merges_objects(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut next = factory::exported_expression(program);
    while let Some(expression) = next {
        let value = unwrap_ts_wrappers(shared::expression_value(expression, bindings));
        let Expression::CallExpression(call) = value else {
            return false;
        };
        let mut arguments = call
            .arguments
            .iter()
            .map(|argument| argument.as_expression());
        next = arguments
            .next()
            .flatten()
            .filter(|_| seen.insert(call.span.start));
        if arguments.flatten().any(|argument| {
            shared::expression_config_object(argument, bindings, &mut BTreeSet::new()).is_some()
        }) {
            return true;
        }
    }
    false
}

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
    // What a spread in this file may set is in `partly_read`.
    all.setup_files
        .retain(|setup| setup.specifier.is_some() || setup.declaration_path != scope.path);
    all.add(without_jest_gaps(|| {
        collect(program, names, bindings, source, scope)
    })?);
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
        result: Ok(()),
    };
    written.visit_program(program);
    written.result?;
    let mut options = written.options;
    assignments::apply(program, names, bindings, source, scope, &mut options)?;
    Ok(options)
}

struct Written<'n, 'b> {
    bindings: &'n BTreeMap<String, &'b Expression<'b>>,
    source: &'n str,
    scope: &'n Scope<'n>,
    options: JestRawOptions,
    result: Result<()>,
}

impl<'a> Visit<'a> for Written<'_, '_> {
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
        let conflicts = |old: &String| one.root_dir.as_ref().is_some_and(|new| new != old);
        if self.options.root_dir.as_ref().is_some_and(conflicts) {
            let line = crate::codebase::ts_source::line_number(self.source, start) as u32;
            let at = Some((self.scope.path, line));
            self.options.set_unread("rootDir", at);
        }
        self.options.add(one);
    }
}
