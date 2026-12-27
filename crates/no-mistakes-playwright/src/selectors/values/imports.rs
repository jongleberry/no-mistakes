use super::export_cache::StaticExportCache;
use super::origin::{distinct, is_pending};
use super::{collect_static_export_values, Access, FileValues, Resolver, StaticValue};
use crate::facts::static_exports::StaticExportValues;
use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use no_mistakes_ts_facts::fx::PathSet;
use oxc_ast::ast::Expression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DEFERRED_PREFIX: &str = "\0no-mistakes-playwright-import:";
pub(super) const PENDING_PREFIX: &str = "\0no-mistakes-playwright-pending:";

/// Where imports of the current file resolve from, and when they are read.
pub(in super::super) struct ImportSource<'s> {
    pub(in super::super) file: &'s Path,
    pub(in super::super) visible_files: Option<&'s PathSet>,
    pub(in super::super) sources: Option<&'s dyn SourceAccess>,
    /// Shared per-run cache for non-deferred reads of imported files.
    pub(in super::super) exports: Option<&'s StaticExportCache>,
    /// Leave a marker for `resolve_deferred_import` instead of reading the file.
    pub(in super::super) defer: bool,
}

#[derive(Deserialize, Serialize)]
struct Pending {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    writes: Vec<Option<String>>,
    path: PathBuf,
    exported: String,
    access: Access,
}

#[derive(Deserialize, Serialize)]
struct Deferred {
    /// Known strings, and one value per import still to be read.
    values: Vec<StaticValue>,
    raw: String,
}

/// One attribute's values once every file's exports are known.
pub struct DeferredValues {
    pub values: Vec<StaticValue>,
    /// The attribute's source text, for when nothing resolved.
    pub raw: String,
}

impl ImportSource<'_> {
    fn read(
        &self,
        specifier: &str,
        exported: &str,
        access: &Access,
        writes: Option<&super::map_writes::MapWrites>,
    ) -> Vec<StaticValue> {
        let path = match (writes, self.visible_files) {
            (Some(maps), _) => maps.paths.get(specifier).cloned().flatten(),
            (_, Some(visible)) => {
                no_mistakes_ts_analysis::fetch::resolve::resolve_import_from_visible(
                    self.file, specifier, visible,
                )
            }
            (_, None) => {
                no_mistakes_ts_analysis::fetch::resolve::resolve_import(self.file, specifier)
            }
        };
        let Some(path) = path else {
            return Vec::new();
        };
        let path = no_mistakes_ts_facts::path_norm::normalize_path(&path);
        if self.defer {
            let pending = Pending {
                writes: writes
                    .and_then(|writes| writes.names.get(&path))
                    .cloned()
                    .unwrap_or_default(),
                path,
                exported: exported.to_string(),
                access: access.clone(),
            };
            return vec![StaticValue::plain(marker(PENDING_PREFIX, &pending))];
        }
        let load = || load_static_exports(&path, self.sources);
        match self.exports {
            Some(cache) => cache.read(&path, load, exported, access),
            None => load().read(exported, access),
        }
    }
}

fn load_static_exports(path: &Path, sources: Option<&dyn SourceAccess>) -> StaticExportValues {
    // Like an import that does not resolve, this leaves the selector dynamic.
    // ast-grep-ignore: no-discarded-source-read
    let Ok(source) = no_mistakes_ts_analysis::source_access::read_prepared_or_open(sources, path)
    else {
        return StaticExportValues::default();
    };
    crate::ast::with_program(path, &source, |program, _| {
        collect_static_export_values(&FileValues::new(path, program))
    })
    .unwrap_or_default()
}

fn marker(prefix: &str, payload: &impl Serialize) -> String {
    let payload = serde_json::to_string(payload).expect("import marker is serializable");
    format!("{prefix}{payload}")
}

/// The distinct strings `expression` can be. With deferred imports the result
/// is one marker that also carries the strings already known.
pub(in super::super) fn resolve<'a>(
    file: &FileValues<'a>,
    expression: &Expression<'a>,
    imports: &ImportSource<'_>,
    raw: &str,
) -> Vec<StaticValue> {
    let read = |specifier: &str, exported: &str, access: &Access| {
        if let Some(visible) = imports.visible_files.filter(|_| imports.defer) {
            file.track_map_writes(visible);
        }
        imports.read(specifier, exported, access, file.map_writes.get())
    };
    let mut values = Resolver::new(file, &read).expression(expression, &Access::Value);
    distinct(&mut values);
    if !values.iter().any(is_pending) {
        return values;
    }
    let deferred = Deferred {
        values,
        raw: raw.to_string(),
    };
    vec![StaticValue::plain(marker(DEFERRED_PREFIX, &deferred))]
}

/// What the file behind one import marker gives.
fn imported(
    marker: &str,
    exports: &HashMap<PathBuf, StaticExportValues>,
) -> Option<Vec<StaticValue>> {
    let payload = marker.strip_prefix(PENDING_PREFIX)?;
    let pending: Pending = serde_json::from_str(payload).ok()?;
    let file = exports.get(&pending.path)?;
    let mut values = file.read(&pending.exported, &pending.access);
    if super::map_writes::changed(file, &pending.exported, &pending.writes) {
        super::origin::at_most(&mut values, Certainty::Partial);
    }
    Some(values)
}

/// Where an imported string was evaluated: the importer's place, and the
/// importer's helper when that is what has several results.
fn placed(found: &StaticValue, marker: &StaticValue) -> StaticValue {
    let mut value = found.clone().at_most(marker.certainty);
    value.conditional |= marker.conditional;
    if let Some(at) = &marker.origin {
        let source = match &value.origin {
            _ if !at.source.is_empty() => Some(at.source.clone()),
            Some(origin) => Some(origin.source.clone()),
            None => None,
        };
        // A call with literal arguments waits for the name of the imported
        // function, which the found value has as its site.
        let declarer = value.origin.as_ref().filter(|_| at.site.starts_with('='));
        let site = declarer.map_or_else(String::new, |origin| origin.site.clone()) + &at.site;
        value.origin = source.map(|source| Origin { source, site });
    }
    value
}

pub fn resolve_deferred_import(
    value: &str,
    exports: &HashMap<PathBuf, StaticExportValues>,
) -> Option<DeferredValues> {
    let payload = value.strip_prefix(DEFERRED_PREFIX)?;
    let deferred: Deferred = serde_json::from_str(payload).ok()?;
    let mut values = Vec::new();
    for mut value in deferred.values {
        let missing = |need: &String| imported(need, exports).is_none_or(|found| found.is_empty());
        if value.needs.iter().any(missing) {
            value = value.at_most(Certainty::Partial);
        }
        if is_pending(&value) {
            let found = imported(&value.text, exports).unwrap_or_default();
            // Several strings behind the only result of a helper with parameters.
            if found.len() > 1 && !value.needs.is_empty() {
                value = value.at_most(Certainty::OneOf);
            }
            values.extend(found.iter().map(|found| placed(found, &value)));
        } else {
            values.push(value);
        }
    }
    distinct(&mut values);
    Some(DeferredValues {
        values,
        raw: deferred.raw,
    })
}
