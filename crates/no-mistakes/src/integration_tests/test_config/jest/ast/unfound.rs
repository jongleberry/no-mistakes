//! A config whose exported object is not found, such as an async function with several
//! statements or `mergeConfig(base, {...})`.

use super::spreads::Scope;
use super::{apply_property, assignments, factory, shared, unwrap_ts_wrappers, JestRawOptions};
use crate::integration_tests::types::UnreadJestOption;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectProperty, Program};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// `roots`, `projects` and `testPathIgnorePatterns` could only narrow the tests, and
/// nothing shows that the object which has them is the config.
const KEYS: [&str; 7] = [
    "testMatch",
    "testRegex",
    "rootDir",
    "setupFiles",
    "setupFilesAfterEnv",
    "globalSetup",
    "globalTeardown",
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

/// Collects the options of every object in the file. Without a `rootDir` in it, Jest uses
/// the folder of the config. Two different ones do not show which applies.
pub(super) fn options(
    program: &Program<'_>,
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
    assignments::apply(
        program,
        &BTreeSet::new(),
        bindings,
        source,
        scope,
        &mut options,
    )?;
    options.test_match_has_dynamic = true;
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
    fn add(&mut self, one: JestRawOptions, start: u32) {
        let options = &mut self.options;
        for (all, new) in [
            (&mut options.test_match, one.test_match),
            (&mut options.test_regex, one.test_regex),
        ] {
            if let Some(new) = new {
                all.get_or_insert_with(Vec::new).extend(new);
            }
        }
        options.test_regex_has_dynamic |= one.test_regex_has_dynamic;
        options.setup_files.extend(one.setup_files);
        options.global_setup.extend(one.global_setup);
        options.unread.extend(one.unread);
        if let Some(new) = one.root_dir {
            if options.root_dir.get_or_insert_with(|| new.clone()) != &new {
                options.unread.push(UnreadJestOption {
                    key: "rootDir",
                    path: self.scope.path.to_path_buf(),
                    line: crate::codebase::ts_source::line_number(self.source, start) as u32,
                });
            }
        }
    }
}
