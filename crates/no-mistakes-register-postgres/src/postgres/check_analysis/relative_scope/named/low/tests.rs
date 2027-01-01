use super::{project, CheckFileFacts, FileIdMap, Path, PathBuf};
use crate::postgres::{
    check_analysis::file::PostgresFileFacts, sql_identifier_syntax, EmbeddedSqlOptions,
};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::postgres_analysis::LiteralSupport;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use std::cell::Cell;

fn facts(path: &Path, profiles: &[EmbeddedSqlOptions]) -> CheckFileFacts {
    let source = std::fs::read_to_string(path).unwrap();
    no_mistakes_core::ast::with_program(path, &source, |program, _| {
        let ts = collect_file_facts_from_program(
            path,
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
        );
        let syntax = sql_identifier_syntax::tests::collect(program, &ts, &source, profiles);
        let plan = no_mistakes_core::codebase::check_facts::CheckFactPlan {
            embedded_sql: true,
            embedded_sql_options: profiles.to_vec(),
            ..Default::default()
        };
        let embedded_sql = crate::postgres::check_analysis::file::embedded::prepared_embedded_sql(
            path.parent().unwrap(),
            path,
            &source,
            program,
            &plan,
        )
        .into_iter()
        .map(|(profile, sql)| (std::sync::Arc::new(profile), sql.into()))
        .collect();
        {
            let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
            __s.parsed = true;
            __s.ts = ts.into();
            __s.postgres_file = PostgresFileFacts {
                embedded_sql,
                sql_identifier_syntax: syntax,
                ..Default::default()
            }
            .into_payload();
            __s
        }
    })
    .unwrap()
}

#[test]
fn repeated_named_calls_trace_once_per_profile_and_cache_misses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/reexport-query-text");
    let profiles = [
        EmbeddedSqlOptions::configured("@synthetic/store", &["query".into()]),
        EmbeddedSqlOptions::configured("@synthetic/store", &["read".into()]),
    ];
    let caller = root.join("cache.ts");
    let mut files = FileIdMap::from_entries(
        ["cache.ts", "second-caller.ts", "bridge.ts", "index.ts"].map(|name| {
            let path = root.join(name);
            let file = facts(&path, &profiles);
            (path, file)
        }),
    );
    let traces = Cell::new(0);
    let misses = Cell::new(0);
    let resolve = |source: &str, _: &Path| match source {
        "./bridge" => Some(root.join("bridge.ts")),
        // This hop is inside trace, so counting it catches a repeated walk
        // even if the initial import resolution itself is cached.
        "./index" => {
            traces.set(traces.get() + 1);
            Some(root.join("index.ts"))
        }
        "@synthetic/unavailable" => {
            misses.set(misses.get() + 1);
            None
        }
        _ => panic!("unexpected resolution of {source}"),
    };
    super::super::project(&mut files, resolve);
    assert_eq!(traces.replace(0), profiles.len());
    assert_eq!(misses.replace(0), profiles.len());
    for (name, expected) in [("cache.ts", 2), ("second-caller.ts", 1)] {
        let sql = &files.get(&root.join(name)).unwrap().postgres().embedded_sql;
        assert_eq!(sql[0].1.pending_relative.typed.proven.len(), expected);
        assert!(sql[1].1.pending_relative.typed.proven.is_empty());
    }
    let mut support = LiteralSupport {
        facts: FileIdMap::default(),
        load: &|_| None,
    };
    project(&mut support, &mut files, &resolve);
    let syntax = &files.get(&caller).unwrap().postgres().sql_identifier_syntax;
    assert_eq!(syntax.named_calls.len(), 8);
    let second = &files
        .get(&root.join("second-caller.ts"))
        .unwrap()
        .postgres()
        .sql_identifier_syntax;
    assert_eq!(second.profiles[0].1.len(), 1);
    assert!(second.profiles[1].1.is_empty());
    assert_eq!(traces.get(), profiles.len());
    assert_eq!(misses.get(), profiles.len());
    assert_eq!(syntax.profiles[0].1.len(), 2);
    assert!(syntax.profiles[1].1.is_empty());
}
