use super::locate::{Located, Locator};
use super::{has_candidates, project};
use crate::postgres::{extract_embedded_sql_from_program, EmbeddedSqlKind, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::sql_source_prerequisites::{
    SqlProjection, SqlSourceKey,
};
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use no_mistakes_core::codebase::ts_source::{discover_visible_paths, FileIdMap};
use no_mistakes_core::diagnostics::{with_observer, InvocationObserver};
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_postgres_engine::check_analysis::locate::MAX_REEXPORT_HOPS;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) fn variant_root(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-required-predicates/variants")
            .join(name),
    )
}

/// Per-file facts exactly as the request pass would collect them, one parse per file.
pub(super) fn prepared_in(
    root: &Path,
    extensions: &[&str],
    options: EmbeddedSqlOptions,
) -> FileIdMap<CheckFileFacts> {
    let mut paths = discover_visible_paths(&root.join("src"));
    paths.retain(|path| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.contains(&extension))
    });
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let source = std::fs::read_to_string(&path).expect("fixture source");
            let file = no_mistakes_core::ast::with_program(&path, &source, |program, _| {
                let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
                __s.ts = Arc::new(collect_file_facts_from_program(
                    &path,
                    TsFactPlan {
                        imports: true,
                        module_bindings: true,
                        ..Default::default()
                    },
                    &TsFactContext::default(),
                    &source,
                    program,
                    None,
                    None,
                ));
                __s.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
                    embedded_sql: vec![(
                        Arc::new(options.clone()),
                        extract_embedded_sql_from_program(&path, program, &source, &options).into(),
                    )],
                    ..Default::default()
                }
                .into_payload();
                __s
            })
            .expect("parse");
            (path, file)
        })
        .collect()
}

pub(super) fn prepared(name: &str) -> FileIdMap<CheckFileFacts> {
    prepared_in(
        &variant_root(name),
        &["mts"],
        EmbeddedSqlOptions::configured("@example/db", &[]),
    )
}

/// Resolves relative specifiers against the fixture's own files.
pub(super) fn resolver<'a>(
    files: &FileIdMap<CheckFileFacts>,
    calls: &'a Mutex<BTreeMap<(PathBuf, String), u32>>,
) -> impl FnMut(&str, &Path) -> Option<PathBuf> + 'a {
    let known = files.keys().cloned().collect::<FxHashSet<_>>();
    move |specifier, from| {
        *calls
            .lock()
            .unwrap()
            .entry((from.to_path_buf(), specifier.to_string()))
            .or_default() += 1;
        let target = normalize_path(&from.parent()?.join(specifier));
        known.contains(&target).then_some(target)
    }
}

pub(super) fn run(name: &str) -> FileIdMap<CheckFileFacts> {
    let mut files = prepared(name);
    let calls = Mutex::new(BTreeMap::new());
    let resolve = resolver(&files, &calls);
    project(&mut files, resolve);
    files
}

pub(super) fn caller_calls(
    files: &FileIdMap<CheckFileFacts>,
) -> Vec<crate::postgres::EmbeddedSqlCall> {
    let (_, caller) = files
        .iter()
        .find(|(path, _)| path.ends_with("src/caller.mts"))
        .expect("caller");
    caller.postgres().embedded_sql[0].1.calls.clone()
}

#[test]
fn failed_reexport_source_survives_cached_lookup_and_completion() {
    let mut files = prepared("imported-barrel");
    let barrel = files
        .keys()
        .find(|path| path.ends_with("src/helpers/index.mts"))
        .cloned()
        .unwrap();
    Arc::make_mut(&mut files.get_mut(&barrel).unwrap().ts).fatal_parse_error = true;
    let calls = Mutex::new(BTreeMap::new());
    let bindings =
        crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(&files);
    let mut locator = Locator::new(&bindings, resolver(&files, &calls));
    let first = locator.locate(&barrel, "ownerVisibleSql");
    assert!(locator.failures.contains(&barrel));
    locator.failures.clear();
    assert_eq!(locator.locate(&barrel, "ownerVisibleSql"), first);
    assert!(locator.failures.contains(&barrel));
    drop(locator);
    let resolve = resolver(&files, &calls);
    project(&mut files, resolve);
    let caller = (&files)
        .into_iter()
        .find(|(path, _)| path.ends_with("src/caller.mts"))
        .unwrap()
        .1;
    let key = SqlSourceKey::profile(
        SqlProjection::Embedded,
        &caller.postgres().embedded_sql[0].0,
    );
    assert!(caller
        .sql_source_prerequisites
        .failures(&key)
        .any(|path| path == &barrel));
}

include!("tests_part1.rs");

include!("tests_part2.rs");

include!("tests_part3.rs");
