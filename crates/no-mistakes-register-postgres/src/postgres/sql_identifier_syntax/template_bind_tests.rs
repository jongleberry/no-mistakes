use super::tests::collect;
use super::*;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-no-offset")
        .join("template-binds-low")
}
fn inspect(name: &str, check: impl FnOnce(&FileFacts, &str)) {
    let path = fixture().join("src").join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_core::ast::with_program(&path, &source, |program, _| {
        let ts = collect_file_facts_from_program(
            &path,
            TsFactPlan {
                module_bindings: true,
                ..Default::default()
            },
            &TsFactContext::default(),
            &source,
            program,
            None,
            None,
        );
        check(
            &collect(
                program,
                &ts,
                &source,
                &[EmbeddedSqlOptions::configured("@example/db", &[])],
            ),
            &source,
        );
    })
    .unwrap();
}
#[test]
fn low_template_binds_use_exact_library_bindings_and_keep_physical_lines() {
    inspect("binds.mts", |facts, source| {
        let calls = &facts.profiles[0].1;
        assert_eq!(
            calls.len(),
            source.lines().filter(|line| line.contains("read(")).count()
        );
        for call in calls {
            assert!(
                matches!(&call.input, Input::Sql { parameterized: Some(_), holes, .. } if holes.is_empty()),
                "{call:?}"
            );
        }
        for call in calls {
            let Input::Sql {
                text, positions, ..
            } = &call.input
            else {
                panic!()
            };
            for fact in super::super::sql_offset_facts(text).unwrap() {
                let origin = positions
                    .iter()
                    .rev()
                    .find(|position| {
                        (position.sql_line as usize, position.sql_column as usize)
                            <= (fact.line, fact.column)
                    })
                    .unwrap();
                let physical = origin.source_line as usize + fact.line - origin.sql_line as usize;
                assert!(source
                    .lines()
                    .nth(physical - 1)
                    .unwrap()
                    .contains("// offset:"));
            }
        }
        let Input::Sql { text, .. } = &calls.last().unwrap().input else {
            panic!()
        };
        assert!(text.contains("$1"));
        assert!(
            !text.contains('\n'),
            "bind source lines must not change SQL text"
        );
    });
}
#[test]
fn low_template_binds_do_not_accept_dynamic_tags_shadowing_writes_or_builder_mutation() {
    for name in ["unknown.mts", "writes.mts"] {
        inspect(name, |facts, source| {
            for call in &facts.profiles[0].1 {
                let line = source.lines().nth(call.line as usize - 1).unwrap();
                if line.contains("// unknown") {
                    assert!(
                        !matches!(
                            call.input,
                            Input::Sql {
                                parameterized: Some(_),
                                ..
                            }
                        ),
                        "{name}: {call:?}"
                    );
                }
            }
        });
    }
}
