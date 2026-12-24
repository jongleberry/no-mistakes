use super::{collect_static_export_values, Access, FileValues, Resolver};
use crate::facts::static_exports::StaticExportValues;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use no_mistakes_ts_facts::fx::PathSet;
use oxc_ast::ast::Expression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DEFERRED_PREFIX: &str = "\0no-mistakes-playwright-import:";
const PENDING_PREFIX: &str = "\0no-mistakes-playwright-pending:";

/// Where imports of the current file resolve from, and when they are read.
pub(in super::super) struct ImportSource<'s> {
    pub(in super::super) file: &'s Path,
    pub(in super::super) visible_files: Option<&'s PathSet>,
    pub(in super::super) sources: Option<&'s dyn SourceAccess>,
    /// Leave a marker for `resolve_deferred_import` instead of reading the file.
    pub(in super::super) defer: bool,
}

#[derive(Deserialize, Serialize)]
struct Pending {
    path: PathBuf,
    exported: String,
    access: Access,
}

#[derive(Deserialize, Serialize)]
struct Deferred {
    values: Vec<String>,
    imports: Vec<Pending>,
    raw: String,
}

/// One attribute's values once every file's exports are known.
pub struct DeferredValues {
    pub values: Vec<String>,
    /// The attribute's source text, for when nothing resolved.
    pub raw: String,
}

impl ImportSource<'_> {
    fn read(&self, specifier: &str, exported: &str, access: &Access) -> Vec<String> {
        let path = match self.visible_files {
            Some(visible) => no_mistakes_ts_analysis::fetch::resolve::resolve_import_from_visible(
                self.file, specifier, visible,
            ),
            None => no_mistakes_ts_analysis::fetch::resolve::resolve_import(self.file, specifier),
        };
        let Some(path) = path else {
            return Vec::new();
        };
        if self.defer {
            let pending = Pending {
                path: no_mistakes_ts_facts::path_norm::normalize_path(&path),
                exported: exported.to_string(),
                access: access.clone(),
            };
            return vec![marker(PENDING_PREFIX, &pending)];
        }
        let Ok(source) =
            no_mistakes_ts_analysis::source_access::read_prepared_or_open(self.sources, &path)
        else {
            return Vec::new();
        };
        crate::ast::with_program(&path, &source, |program, _| {
            collect_static_export_values(&FileValues::new(program))
                .values(exported, access)
                .to_vec()
        })
        .unwrap_or_default()
    }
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
) -> Vec<String> {
    let read = |specifier: &str, exported: &str, access: &Access| {
        imports.read(specifier, exported, access)
    };
    let mut values = Resolver::new(file, &read).expression(expression, &Access::Value);
    let mut seen = no_mistakes_ts_facts::fx::FxHashSet::default();
    values.retain(|value| seen.insert(value.clone()));
    if !values.iter().any(|value| value.starts_with(PENDING_PREFIX)) {
        return values;
    }
    let mut deferred = Deferred {
        values: Vec::new(),
        imports: Vec::new(),
        raw: raw.to_string(),
    };
    for value in values {
        match value.strip_prefix(PENDING_PREFIX) {
            Some(pending) => deferred
                .imports
                .extend(serde_json::from_str::<Pending>(pending).ok()),
            None => deferred.values.push(value),
        }
    }
    vec![marker(DEFERRED_PREFIX, &deferred)]
}

pub fn resolve_deferred_import(
    value: &str,
    exports: &HashMap<PathBuf, StaticExportValues>,
) -> Option<DeferredValues> {
    let payload = value.strip_prefix(DEFERRED_PREFIX)?;
    let deferred: Deferred = serde_json::from_str(payload).ok()?;
    let mut values = deferred.values;
    for pending in &deferred.imports {
        if let Some(file) = exports.get(&pending.path) {
            values.extend_from_slice(file.values(&pending.exported, &pending.access));
        }
    }
    let mut seen = no_mistakes_ts_facts::fx::FxHashSet::default();
    values.retain(|value| seen.insert(value.clone()));
    Some(DeferredValues {
        values,
        raw: deferred.raw,
    })
}
