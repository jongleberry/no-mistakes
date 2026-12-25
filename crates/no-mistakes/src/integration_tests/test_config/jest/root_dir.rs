//! Reading `rootDir` from a Jest config, shared between the test planner and
//! the rules that interpret `<rootDir>` in matchers.

use super::super::shared;
use super::ast::factory::returned_object;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::line_number;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod inline;
mod json;
mod value;

pub(crate) use inline::inline_project_objects;
pub(crate) use value::evaluate_root_dir_value;

/// How the `rootDir` of one Jest config reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RootDirReading {
    /// No `rootDir` is written: Jest uses the folder of the config file.
    Absent,
    /// A literal `rootDir`, resolved against the config file's folder.
    Literal(String),
    /// A `rootDir` is written but is not a literal the reader supports, or the
    /// config itself cannot be read, so whether one is written is unknown.
    Unreadable { line: u32 },
}

/// One inline project object of the `projects` array: its byte span in the
/// config source and the reading of its own `rootDir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InlineProjectReading {
    pub start: usize,
    pub end: usize,
    pub root_dir: RootDirReading,
}

/// Everything the rules read from one Jest config, computed in one parse:
/// the top-level `rootDir` reading and the inline projects of its `projects`
/// array. Repeated calls reuse the invocation's cached parse.
#[derive(Debug, Clone)]
pub(crate) struct JestConfigReading {
    pub root_dir: RootDirReading,
    pub inline_projects: Vec<InlineProjectReading>,
}

/// Read one Jest config once. JSON is data: its inline projects read with the
/// top-level base, so no objects are sliced here. A file that does not parse,
/// and a config whose exported object cannot be found, are unreadable rather
/// than "no `rootDir`".
pub(crate) fn read_jest_config(path: &Path, source: &str) -> JestConfigReading {
    if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
        return JestConfigReading {
            root_dir: json::read_json_root_dir(source),
            inline_projects: Vec::new(),
        };
    }
    crate::integration_tests::runner_config::with_program(path, source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let Some(object) = shared::default_export_object(program, &bindings)
            .or_else(|| returned_object(program, &bindings))
        else {
            return JestConfigReading {
                root_dir: RootDirReading::Unreadable { line: 1 },
                inline_projects: Vec::new(),
            };
        };
        let root_dir = root_dir_in_object(object, &bindings, source, &mut BTreeSet::new())
            .unwrap_or(RootDirReading::Absent);
        let inline_projects = inline_project_objects(&bindings, object)
            .iter()
            .map(|inline| InlineProjectReading {
                start: inline.span().start as usize,
                end: inline.span().end as usize,
                root_dir: read_object_root_dir(inline, &bindings, source),
            })
            .collect();
        JestConfigReading {
            root_dir,
            inline_projects,
        }
    })
    .unwrap_or(JestConfigReading {
        root_dir: RootDirReading::Unreadable { line: 1 },
        inline_projects: Vec::new(),
    })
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

/// The `rootDir` reading of one configuration object, such as an inline
/// project, with the same file's top-level bindings.
pub(crate) fn read_object_root_dir<'a>(
    object: &ObjectExpression<'a>,
    bindings: &BTreeMap<String, &Expression<'a>>,
    source: &str,
) -> RootDirReading {
    root_dir_in_object(object, bindings, source, &mut BTreeSet::new())
        .unwrap_or(RootDirReading::Absent)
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
