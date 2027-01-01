use crate::CheckFileFactsPostgresExt as _;
// Output cases moved to cli_postgres_snapshot_require_query_annotation.
use super::*;

#[test]
fn conditional_paths_preserve_only_live_backedge_witnesses() {
    crate::tests::install_for_test();
    let root = super::tests::fixture("loop-path-witness");
    let file = root.join("src/query.mts");
    for effort in [
        no_mistakes_core::config::v2::Effort::Low,
        no_mistakes_core::config::v2::Effort::Max,
    ] {
        let mut config = super::tests::config_with_options(
            "importSpecifier: '@example/db'\nexecutorNames: [read]\nunanalyzableSql: ignore",
        );
        config.effort = Some(effort);
        let files = [file.clone()];
        let sources = super::super::source_store_for_files(&files);
        no_mistakes_core::codebase::rules::analysis_policy::prepare_rule_analysis(
            &root,
            &mut config,
            &files,
            &sources,
        )
        .unwrap();
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            effort
        );
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let _facts = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
            no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
                &root, &config, &files, &sources, RULE_ID,
            )
            .unwrap()
        });
        let roots = observer
            .snapshot()
            .work
            .get("postgres.annotation.roots")
            .copied()
            .unwrap_or(0);
        assert_eq!(
            roots == 0,
            effort == no_mistakes_core::config::v2::Effort::Low
        );
    }
}

#[test]
fn malformed_loop_and_source_false_positive_do_not_build_a_binding_index() {
    crate::tests::install_for_test();
    for (name, expected_visits, expect_error) in [("malformed", 0, true), ("format", 0, false)] {
        let root = super::tests::fixture("loop-carried-reassignment");
        let files = [root.join(format!("src/{name}.mts"))];
        let config = super::tests::config_with_options(
            "importSpecifier: '@example/db'\nexecutorNames: [read]",
        );
        let sources = super::super::source_store_for_files(&files);
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let facts = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
            no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
                &root, &config, &files, &sources, RULE_ID,
            )
            .unwrap()
        });
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("postgres.annotation.head_syntax_visits")
                .copied()
                .unwrap_or(0),
            expected_visits
        );
        assert_eq!(
            work.get("postgres.annotation.head_binding_indexes")
                .copied()
                .unwrap_or(0),
            0
        );
        assert!(facts
            .ts
            .values()
            .all(|file| file.postgres().query_annotation_heads.is_none()));
        assert_eq!(
            facts.ts.values().any(|file| file.parse_error.is_some()),
            expect_error
        );
    }
}

#[test]
fn called_condition_writes_invalidate_only_the_same_binding() {
    crate::tests::install_for_test();
    let root = super::tests::fixture("loop-condition-writes");
    for effort in ["low", "max"] {
        let mut config = no_mistakes_core::config::v2::load_v2_config(
            &root,
            Some(&root.join(format!(".no-mistakes-{effort}.yml"))),
        )
        .unwrap();
        let files = [root.join("src/query.mts")];
        let sources = super::super::source_store_for_files(&files);
        no_mistakes_core::codebase::rules::analysis_policy::prepare_rule_analysis(
            &root,
            &mut config,
            &files,
            &sources,
        )
        .unwrap();
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            if effort == "low" {
                no_mistakes_core::config::v2::Effort::Low
            } else {
                no_mistakes_core::config::v2::Effort::Max
            }
        );
    }
}
