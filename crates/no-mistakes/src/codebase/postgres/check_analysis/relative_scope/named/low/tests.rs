use super::{project, CheckFileFacts, FileIdMap, Path, PathBuf};
use crate::codebase::postgres::{
    check_analysis::file::PostgresFileFacts, sql_identifier_syntax, EmbeddedSqlOptions,
};
use crate::codebase::postgres_analysis::LiteralSupport;
use crate::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use std::cell::Cell;

fn facts(path: &Path, profiles: &[EmbeddedSqlOptions]) -> CheckFileFacts {
    let source = std::fs::read_to_string(path).unwrap();
    crate::ast::with_program(path, &source, |program, _| {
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
        CheckFileFacts {
            parsed: true,
            ts: ts.into(),
            postgres_file: PostgresFileFacts {
                sql_identifier_syntax: syntax,
                ..Default::default()
            }
            .into_payload(),
            ..Default::default()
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
    let mut files = FileIdMap::from_entries(["cache.ts", "bridge.ts", "index.ts"].map(|name| {
        let path = root.join(name);
        let file = facts(&path, &profiles);
        (path, file)
    }));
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
    let mut support = LiteralSupport {
        facts: FileIdMap::default(),
        load: &|_| None,
    };
    project(&mut support, &mut files, &resolve);
    let syntax = &files.get(&caller).unwrap().postgres().sql_identifier_syntax;
    assert_eq!(syntax.named_calls.len(), 8);
    assert_eq!(traces.get(), profiles.len());
    assert_eq!(misses.get(), profiles.len());
    assert_eq!(syntax.profiles[0].1.len(), 2);
    assert!(syntax.profiles[1].1.is_empty());
}
