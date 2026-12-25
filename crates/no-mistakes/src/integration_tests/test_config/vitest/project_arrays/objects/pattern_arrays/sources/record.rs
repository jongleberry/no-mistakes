//! Records the objects that gave a config its lists. A statement such as
//! `groups.unit.include.push('...')` changes the list behind `...groups.unit`.
use super::super::super::super::import_bindings;
use super::{holders, import_names, Ctx, ImportBinding};
use crate::integration_tests::test_config::vitest::{ListSource, Options};
use oxc_ast::ast::{Expression, ObjectExpression, Program};
use std::collections::BTreeSet;
use std::path::Path;

pub(in super::super::super) fn add_holders(
    options: &mut Options,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) {
    add(options, holders::of_value(value, ctx), ctx.path);
}

/// The same for an object that another module exports, or for a member of it.
pub(in super::super::super) fn add_export_holders(
    options: &mut Options,
    object: &ObjectExpression<'_>,
    member: Option<&str>,
    ctx: &Ctx<'_, '_>,
) {
    add(options, holders::of_object(object, member, ctx), ctx.path);
}

/// The same for a module that imports an object and exports it again.
pub(in super::super::super) fn add_reexport_holders(
    options: &mut Options,
    program: &Program<'_>,
    object: &ImportBinding,
    path: &Path,
) {
    add(
        options,
        import_names(&import_bindings(program), object),
        path,
    );
}

fn add(options: &mut Options, names: BTreeSet<String>, module: &Path) {
    if names.is_empty() {
        return;
    }
    let source = |bare, patterns| ListSource {
        module: module.to_path_buf(),
        names: names.clone(),
        patterns,
        bare,
    };
    let bare = options.include.is_none();
    options.include_sources.push(source(bare, Vec::new()));
    if let Some(exclude) = options.exclude.clone() {
        options.exclude_sources.push(source(false, exclude));
    }
}
