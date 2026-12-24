//! Reading `rootDir` from a Jest config, shared between the test planner and
//! the rules that interpret `<rootDir>` in matchers.

use super::super::shared;
use super::ast::factory::returned_object;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// How the `rootDir` of one Jest config reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RootDirReading {
    /// No `rootDir` is written: Jest uses the folder of the config file.
    Absent,
    /// A literal `rootDir`, resolved against the config file's folder.
    Literal(String),
    /// A `rootDir` is written but is not a literal the reader supports.
    Unreadable { line: u32 },
}

/// The `rootDir` of the exported configuration object, read the way the test
/// planner reads it: the default export or a parameterless factory's return,
/// local object spreads, `const` aliases, plain strings and static template
/// literals, and `__dirname` for the config file's own folder.
pub(crate) fn read_root_dir(path: &Path, source: &str) -> RootDirReading {
    crate::ast::with_program(path, source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let Some(object) = shared::default_export_object(program, &bindings)
            .or_else(|| returned_object(program, &bindings))
        else {
            return RootDirReading::Absent;
        };
        root_dir_in_object(object, &bindings, source, &mut BTreeSet::new())
            .unwrap_or(RootDirReading::Absent)
    })
    .unwrap_or(RootDirReading::Absent)
}

fn root_dir_in_object<'a>(
    object: &ObjectExpression<'a>,
    bindings: &BTreeMap<String, &Expression<'a>>,
    source: &str,
    seen_spreads: &mut BTreeSet<String>,
) -> Option<RootDirReading> {
    let mut reading = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(target) =
                    shared::expression_config_object(&spread.argument, bindings, seen_spreads)
                {
                    if let Some(nested) = root_dir_in_object(target, bindings, source, seen_spreads)
                    {
                        reading = Some(nested);
                    }
                }
            }
            ObjectPropertyKind::ObjectProperty(property) => {
                if shared::property_key_name(&property.key).as_deref() != Some("rootDir") {
                    continue;
                }
                let value = shared::expression_value(&property.value, bindings);
                reading = Some(evaluate_root_dir(value, source));
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    reading
}

/// The literal of one `rootDir` value after `const` aliases are resolved, as
/// the test planner reads it: `__dirname` is the config file's own folder.
pub(crate) fn evaluate_root_dir_value(value: &Expression<'_>, source: &str) -> Option<String> {
    let value = unwrap_ts_wrappers(value);
    if matches!(value, Expression::Identifier(id) if id.name == "__dirname") {
        return Some(".".to_string());
    }
    shared::optional_string(value, source)
}

fn evaluate_root_dir(value: &Expression<'_>, source: &str) -> RootDirReading {
    match evaluate_root_dir_value(value, source) {
        Some(literal) => RootDirReading::Literal(literal),
        None => RootDirReading::Unreadable {
            line: line_number(source, value.span().start) as u32,
        },
    }
}

/// The folder `<rootDir>` means: the literal resolved against the config
/// file's folder, or that folder when no `rootDir` is written.
pub(crate) fn resolve_effective_root_dir(config_dir: &Path, root_dir: Option<&str>) -> PathBuf {
    match root_dir {
        Some(raw) => normalize_path(&config_dir.join(raw)),
        None => normalize_path(config_dir),
    }
}
