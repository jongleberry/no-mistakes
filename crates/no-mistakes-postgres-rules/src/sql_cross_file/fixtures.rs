//! Unit fixtures borrow the same fields as the core adapter. Only test inputs own TS facts.
use super::prepared::*;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_ts_facts::extract::*;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
mod edges;
pub use edges::*;
pub fn rule_fixture_root(name: &str) -> PathBuf {
    RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new("../../test-cases/rules"),
    )
    .join(name)
    .join("fixture")
}

pub fn fixture_root(name: &str) -> PathBuf {
    RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new("../no-mistakes/fixtures"),
    )
    .join(name)
}

#[derive(Default, Clone)]
pub struct TsFileFacts {
    pub value_flow: ValueFlowFacts,
    pub parse_error: Option<String>,
    pub operational_error: Option<String>,
    pub imports: Vec<ExtractedImport>,
    pub imported_bindings: Vec<ImportedBinding>,
    pub exported_bindings: Vec<ExportedBinding>,
    pub function_calls: Vec<FunctionCall>,
    pub callable_bindings: Vec<(usize, String, CallableId)>,
    pub callable_scope_ids: Vec<(CallableId, String)>,
    pub star_reexport_specifiers: Vec<String>,
    pub eager_require_specifiers: Vec<String>,
}

#[derive(Default)]
pub struct PostgresFileFacts {
    pub embedded_sql: Vec<(EmbeddedSqlOptions, EmbeddedSqlFileFacts)>,
}

#[derive(Default)]
pub struct CheckFileFacts {
    pub ts: Arc<TsFileFacts>,
    pub postgres_file: PostgresFileFacts,
}

#[derive(Default)]
pub struct CheckFactMap {
    pub files: Vec<PathBuf>,
    pub ts: HashMap<PathBuf, Arc<CheckFileFacts>>,
}

impl CheckFactMap {
    pub fn get_ts_facts(&self, path: &Path) -> Option<&TsFileFacts> {
        self.ts.get(path).map(|file| file.ts.as_ref())
    }
}

impl Facts for CheckFactMap {
    fn graph_file_universe(&self) -> &[PathBuf] {
        &self.files
    }
    fn ts_files(&self) -> Box<dyn Iterator<Item = (&PathBuf, &ValueFlowFacts)> + '_> {
        Box::new(self.ts.iter().map(|(file, f)| (file, &f.ts.value_flow)))
    }
    fn get_ts_facts(&self, path: &Path) -> Option<FileFacts<'_>> {
        let ts = self.get_ts_facts(path)?;
        Some(FileFacts {
            parse_error: ts.parse_error.as_deref(),
            operational_error: ts.operational_error.as_deref(),
            value_flow: &ts.value_flow,
            imports: &ts.imports,
            imported_bindings: &ts.imported_bindings,
            exported_bindings: &ts.exported_bindings,
            function_calls: &ts.function_calls,
            callable_bindings: &ts.callable_bindings,
            callable_scope_ids: &ts.callable_scope_ids,
            star_reexport_specifiers: &ts.star_reexport_specifiers,
            eager_require_specifiers: &ts.eager_require_specifiers,
        })
    }
    fn embedded_sql(
        &self,
        path: &Path,
        options: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&EmbeddedSqlFileFacts> {
        self.ts
            .get(path)
            .and_then(|file| {
                file.postgres_file
                    .embedded_sql
                    .iter()
                    .find(|(o, _)| o == options)
            })
            .map(|(_, sql)| sql)
            .ok_or_else(|| anyhow::anyhow!("missing SQL"))
    }
}

pub fn collect_ts_facts(files: &[PathBuf]) -> HashMap<PathBuf, TsFileFacts> {
    files
        .iter()
        .map(|file| {
            let Ok(source) = std::fs::read_to_string(file) else {
                return (
                    file.clone(),
                    TsFileFacts {
                        parse_error: Some("missing".into()),
                        operational_error: Some("missing".into()),
                        ..Default::default()
                    },
                );
            };
            let ts = no_mistakes_ts_facts::ast::with_program(file, &source, |program, source| {
                let mut facts = extract_import_facts_from_program_with_source_and_demands(
                    program, source, false, false, true,
                );
                no_mistakes_postgres_engine::query_annotation::mark_member_tags(
                    program,
                    &mut facts.value_flow,
                );
                facts
            })
            .unwrap();
            (
                file.clone(),
                TsFileFacts {
                    value_flow: ts.value_flow,
                    imports: ts.imports,
                    imported_bindings: ts.imported_bindings,
                    exported_bindings: ts.exported_bindings,
                    function_calls: ts.function_calls,
                    callable_bindings: ts.callable_bindings,
                    callable_scope_ids: ts.callable_scope_ids,
                    star_reexport_specifiers: ts.star_reexport_specifiers,
                    eager_require_specifiers: ts.eager_require_specifiers,
                    ..Default::default()
                },
            )
        })
        .collect()
}
