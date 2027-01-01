use super::AnnotationHeads;
use crate::postgres::check_analysis::file::test_support::collect_file_facts_from_program;
use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactPlan;

#[test]
fn builtin_helpers_require_runtime_imports_and_selected_annotation_profiles() {
    let root =
        no_mistakes_core::test_support::rule_fixture_root("postgres-require-query-annotation");
    let profile = EmbeddedSqlOptions::configured("pg", &[])
        .with_scoped_executors(&[], &["PoolClient".into()]);
    for (fixture, annotation, selected, expected) in [
        ("copy-streams/src/query.mts", true, true, true),
        ("copy-streams/src/query.mts", false, true, false),
        ("copy-streams/src/query.mts", true, false, false),
        (
            "copy-streams-import-gates/namespace-only.mts",
            true,
            true,
            true,
        ),
        (
            "copy-streams-import-gates/to-alias-only.mts",
            true,
            true,
            true,
        ),
        ("copy-streams-import-gates/type-only.mts", true, true, false),
        (
            "copy-streams-import-gates/inline-type-only.mts",
            true,
            true,
            false,
        ),
        (
            "copy-streams-import-gates/default-only.mts",
            true,
            true,
            false,
        ),
        (
            "copy-streams-import-gates/side-effect-only.mts",
            true,
            true,
            false,
        ),
        (
            "copy-streams-import-gates/unrelated-export.mts",
            true,
            true,
            false,
        ),
        (
            "copy-streams-import-gates/comment-only.mts",
            true,
            true,
            false,
        ),
    ] {
        let path = root.join(fixture);
        let source = std::fs::read_to_string(&path).unwrap();
        let plan = CheckFactPlan {
            query_annotation: annotation,
            query_annotation_options: Some(vec![if selected {
                profile.clone()
            } else {
                EmbeddedSqlOptions::configured("other", &[])
            }]),
            embedded_sql_options: vec![profile.clone()],
            ..Default::default()
        };
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let file = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
            no_mistakes_core::ast::with_program(&path, &source, |program, source| {
                collect_file_facts_from_program(&root, &path, &plan, None, source, program, None)
            })
            .unwrap()
        });
        assert_eq!(
            file.postgres().query_annotation_heads.is_some(),
            expected,
            "{fixture}"
        );
        assert_eq!(file.ts.module_bindings.is_some(), expected, "{fixture}");
        if expected {
            let heads: &AnnotationHeads = super::view(&file).heads.unwrap();
            let span = file.postgres().embedded_sql[0].1.call_spans[0];
            assert_eq!(heads.helper(span, &[]), None);
            assert_eq!(
                heads.annotation_helper(span, &[]),
                Some(super::HeadProof::Literal)
            );
        }
        assert_eq!(
            observer
                .snapshot()
                .work
                .contains_key("postgres.annotation.head_syntax_visits"),
            expected,
            "{fixture}: annotation={annotation}, selected={selected}"
        );
    }
}

#[test]
fn builtin_template_heads_preserve_exact_helper_and_namespace_key_grammar() {
    use super::HeadProof::{Literal, Missing, Unproven};
    let root =
        no_mistakes_core::test_support::rule_fixture_root("postgres-require-query-annotation");
    let path = root.join("copy-streams-prefix-boundaries/src/query.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let profile = EmbeddedSqlOptions::configured("pg", &[])
        .with_scoped_executors(&[], &["PoolClient".into()]);
    let expected = [
        Some(Literal),
        Some(Literal),
        Some(Literal),
        Some(Literal),
        Some(Literal),
        Some(Unproven),
        Some(Unproven),
        Some(Unproven),
        Some(Unproven),
        Some(Missing),
        Some(Unproven),
        None,
        None,
        Some(Unproven),
        Some(Unproven),
        Some(Missing),
        Some(Missing),
    ];
    no_mistakes_core::ast::with_program(&path, &source, |program, source| {
        let file = collect_file_facts_from_program(
            &root,
            &path,
            &CheckFactPlan {
                query_annotation: true,
                query_annotation_options: Some(vec![profile.clone()]),
                embedded_sql_options: vec![profile],
                ..Default::default()
            },
            None,
            source,
            program,
            None,
        );
        let heads: &AnnotationHeads = super::view(&file).heads.unwrap();
        let spans = &file.postgres().embedded_sql[0].1.call_spans;
        assert_eq!(spans.len(), expected.len());
        for (index, (&span, expected)) in spans.iter().zip(expected).enumerate() {
            assert_eq!(heads.annotation_helper(span, &[]), expected, "case {index}");
            if index < 5 {
                assert_eq!(
                    heads.helper(
                        span,
                        &["pg-copy-streams#from".into(), "pg-copy-streams#to".into()]
                    ),
                    Some(Unproven),
                    "annotation prefix proof must not widen exact helpers"
                );
            }
        }
    })
    .unwrap();
}
