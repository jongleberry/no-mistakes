// no-mistakes-disable-file test-correspondence: spans template_relations, executors, units, and embedded walk end-to-end
use super::super::{
    template_relations_with_options, ParseFailure, TemplateRelationFacts, TemplateRelationOptions,
};
use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions, TrustedSqlTag};
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::{Path, PathBuf};

fn fixture_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/sql-relations/executors-fixture/src")
        .join(name)
}

fn read_with(
    file: &str,
    tags: &[TrustedSqlTag],
    executors: EmbeddedSqlOptions,
) -> TemplateRelationFacts {
    let path = fixture_file(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(&path).unwrap_or_else(|_| SourceType::ts());
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, source_type);
    let failure = parsed.diagnostics.first().map(|diagnostic| ParseFailure {
        offset: diagnostic
            .labels
            .iter()
            .next()
            .map(|label| label.offset() as usize),
    });
    let options = TemplateRelationOptions {
        identifier_helpers: Default::default(),
        constants: Default::default(),
        tags: tags.to_vec(),
        executors: Some(executors),
    };
    template_relations_with_options(Path::new(file), &parsed.program, &source, &options, failure)
}

fn relations(facts: &TemplateRelationFacts) -> Vec<String> {
    facts
        .relations
        .iter()
        .map(|row| format!("{} {} {:?}", row.line, row.name, row.access))
        .collect()
}

fn unresolved(facts: &TemplateRelationFacts) -> Vec<String> {
    facts
        .unresolved
        .iter()
        .map(|(line, reason)| format!("{line} {}", reason.code()))
        .collect()
}

#[test]
fn postgres_rules_walk_stays_unchanged_without_namespace_gate() {
    let options = EmbeddedSqlOptions::configured("@example/db", &[])
        .with_extra_executor_names(Some(&["runCustom".to_string()]));
    assert!(!options.read_namespace_executors);

    let ns_path = fixture_file("matrix-namespace.ts");
    let ns_source = std::fs::read_to_string(&ns_path).unwrap();
    let ns_default = extract_embedded_sql_from_source(&ns_path, &ns_source, &options);
    let default_callees: Vec<_> = ns_default
        .calls
        .iter()
        .map(|call| format!("{}:{}", call.line, call.callee))
        .collect();
    assert_eq!(default_callees, ["5:query"]);
    assert!(ns_default.unread_executor_lines.is_empty());

    let choices_path = fixture_file("choices.ts");
    let choices_source = std::fs::read_to_string(&choices_path).unwrap();
    let choices_default =
        extract_embedded_sql_from_source(&choices_path, &choices_source, &options);
    assert!(choices_default.unread_executor_lines.is_empty());
    let unproven_lines: Vec<_> = choices_default
        .unproven_member_queries
        .iter()
        .map(|site| site.line)
        .collect();
    assert_eq!(unproven_lines, [14, 17, 18]);

    let mut gated = options;
    gated.read_namespace_executors = true;
    let ns_gated = extract_embedded_sql_from_source(&ns_path, &ns_source, &gated);
    let gated_callees: Vec<_> = ns_gated
        .calls
        .iter()
        .map(|call| format!("{}:{}", call.line, call.callee))
        .collect();
    assert_eq!(
        gated_callees,
        [
            "5:query",
            "6:read",
            "7:write",
            "8:write",
            "9:runCustom",
            "10:read",
            "15:read"
        ]
    );
    assert_eq!(ns_gated.unread_executor_lines, [11, 12, 16]);
}

#[test]
fn every_import_form_honors_every_executor_selection_mode() {
    let base = || EmbeddedSqlOptions::configured("@example/db", &[]);
    let modes = [
        ("default", base()),
        (
            "replace",
            EmbeddedSqlOptions::configured("@example/db", &["runCustom".to_string()]),
        ),
        (
            "extra",
            base().with_extra_executor_names(Some(&["runCustom".to_string()])),
        ),
        (
            "exclude-read",
            base().with_exclude_executor_names(&["read".to_string()]),
        ),
        (
            "exclude-query",
            base().with_exclude_executor_names(&["query".to_string()]),
        ),
        (
            "exclude-all",
            base().with_exclude_executor_names(&[
                "query".to_string(),
                "read".to_string(),
                "write".to_string(),
            ]),
        ),
    ];

    let expected_direct = [
        (
            "default",
            vec![
                "4 direct_query_items Read",
                "5 direct_read_orders Read",
                "6 direct_write_accounts Write",
            ],
            vec!["7 unread-argument"],
        ),
        ("replace", vec!["8 direct_custom_events Read"], vec![]),
        (
            "extra",
            vec![
                "4 direct_query_items Read",
                "5 direct_read_orders Read",
                "6 direct_write_accounts Write",
                "8 direct_custom_events Read",
            ],
            vec!["7 unread-argument"],
        ),
        (
            "exclude-read",
            vec!["4 direct_query_items Read", "6 direct_write_accounts Write"],
            vec!["7 unread-argument"],
        ),
        (
            "exclude-query",
            vec!["5 direct_read_orders Read", "6 direct_write_accounts Write"],
            vec!["7 unread-argument"],
        ),
        ("exclude-all", vec![], vec![]),
    ];

    let expected_renamed = [
        (
            "default",
            vec![
                "15 renamed_query_items Read",
                "16 renamed_read_orders Read",
                "17 renamed_write_accounts Write",
            ],
            vec!["18 unread-argument"],
        ),
        ("replace", vec!["19 renamed_custom_events Read"], vec![]),
        (
            "extra",
            vec![
                "15 renamed_query_items Read",
                "16 renamed_read_orders Read",
                "17 renamed_write_accounts Write",
                "19 renamed_custom_events Read",
            ],
            vec!["18 unread-argument"],
        ),
        (
            "exclude-read",
            vec![
                "15 renamed_query_items Read",
                "17 renamed_write_accounts Write",
            ],
            vec!["18 unread-argument"],
        ),
        (
            "exclude-query",
            vec![
                "16 renamed_read_orders Read",
                "17 renamed_write_accounts Write",
            ],
            vec!["18 unread-argument"],
        ),
        ("exclude-all", vec![], vec![]),
    ];

    let expected_ns = [
        (
            "default",
            vec![
                "5 ns_query_items Read",
                "6 ns_read_orders Read",
                "7 ns_write_accounts Write",
                "10 ns_bracket_read_shipments Read",
                "15 ns_alias_read_invoices Read",
            ],
            vec![
                "8 unread-argument",
                "11 unread-argument",
                "12 unread-argument",
                "16 unread-argument",
            ],
        ),
        (
            "replace",
            vec!["9 ns_custom_events Read"],
            vec![
                "11 unread-argument",
                "12 unread-argument",
                "16 unread-argument",
            ],
        ),
        (
            "extra",
            vec![
                "5 ns_query_items Read",
                "6 ns_read_orders Read",
                "7 ns_write_accounts Write",
                "9 ns_custom_events Read",
                "10 ns_bracket_read_shipments Read",
                "15 ns_alias_read_invoices Read",
            ],
            vec![
                "8 unread-argument",
                "11 unread-argument",
                "12 unread-argument",
                "16 unread-argument",
            ],
        ),
        (
            "exclude-read",
            vec!["5 ns_query_items Read", "7 ns_write_accounts Write"],
            vec![
                "8 unread-argument",
                "11 unread-argument",
                "12 unread-argument",
                "16 unread-argument",
            ],
        ),
        (
            "exclude-query",
            vec![
                "6 ns_read_orders Read",
                "7 ns_write_accounts Write",
                "10 ns_bracket_read_shipments Read",
                "15 ns_alias_read_invoices Read",
            ],
            vec![
                "8 unread-argument",
                "11 unread-argument",
                "12 unread-argument",
                "16 unread-argument",
            ],
        ),
        ("exclude-all", vec![], vec![]),
    ];

    for (label, options) in &modes {
        let direct = read_with("matrix-direct.ts", &[], options.clone());
        let (_, exp_rel, exp_unr) = expected_direct.iter().find(|r| r.0 == *label).unwrap();
        assert_eq!(&relations(&direct), exp_rel, "direct {label}");
        assert_eq!(&unresolved(&direct), exp_unr, "direct unresolved {label}");

        let renamed = read_with("matrix-renamed.ts", &[], options.clone());
        let (_, exp_rel, exp_unr) = expected_renamed.iter().find(|r| r.0 == *label).unwrap();
        assert_eq!(&relations(&renamed), exp_rel, "renamed {label}");
        assert_eq!(&unresolved(&renamed), exp_unr, "renamed unresolved {label}");

        let ns = read_with("matrix-namespace.ts", &[], options.clone());
        let (_, exp_rel, exp_unr) = expected_ns.iter().find(|r| r.0 == *label).unwrap();
        assert_eq!(&relations(&ns), exp_rel, "namespace {label}");
        assert_eq!(&unresolved(&ns), exp_unr, "namespace unresolved {label}");
    }
}

#[test]
fn scoped_handles_read_only_direct_and_query_members() {
    let options = EmbeddedSqlOptions::configured("@example/db", &[])
        .with_extra_executor_names(Some(&["runCustom".to_string()]))
        .with_scoped_executors(&["getClient".to_string()], &["DbClient".to_string()]);
    let facts = read_with("scoped-members.ts", &[], options);
    assert_eq!(
        relations(&facts),
        [
            "6 factory_query_items Read",
            "7 factory_direct_orders Read",
            "17 typed_query_accounts Read",
            "18 typed_direct_events Read",
        ]
    );
    assert!(unresolved(&facts).is_empty());
}

#[test]
fn conditional_and_fallback_executor_choices_report_unread_argument() {
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = read_with("choices.ts", &[], options);
    assert_eq!(relations(&facts), ["24 choice_both Read"]);
    assert_eq!(
        unresolved(&facts),
        [
            "14 unread-argument",
            "15 unread-argument",
            "17 unread-argument",
            "18 unread-argument",
            "19 unread-argument",
            "21 unread-argument",
            "30 unread-argument",
            "31 unread-argument",
            "33 unread-argument",
        ]
    );
}

#[test]
fn tagged_builder_handed_to_helper_before_execution_reports_unread_argument() {
    let tags = [TrustedSqlTag {
        module: "@example/db".to_string(),
        name: "sql".to_string(),
    }];
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = read_with("handed-builder.ts", &tags, options);
    assert_eq!(
        relations(&facts),
        [
            "5 handed_items Read",
            "7 handed_items Read",
            "9 aliased_orders Read",
            "12 aliased_orders Read",
            "14 local_accounts Read",
            "18 reused_events Read",
            "22 after_shipments Read",
            "23 after_shipments Read",
            "30 handed_interpolated_orders Read",
            "34 handed_where_invoices Read",
            "38 handed_wrapped_tickets Read",
            "39 handed_wrapped_tickets Read",
            "42 plain_bind_customers Read",
            "46 local_interpolated_projects Read",
        ]
    );
    assert_eq!(
        unresolved(&facts),
        [
            "7 unread-argument",
            "12 unread-argument",
            "30 unread-argument",
            "34 unread-argument",
            "39 unread-argument",
        ]
    );
}

#[test]
fn memoized_fragment_fanout_and_empty_string_binds_behave_accurately() {
    let tags = [TrustedSqlTag {
        module: "@example/db".to_string(),
        name: "sql".to_string(),
    }];
    let path = fixture_file("handed-memo.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, SourceType::ts());
    let mut call_starts = std::collections::HashSet::new();
    for line_needle in [
        "await query(sql`SELECT id FROM fanout_items",
        "await query(sql`SELECT id FROM empty_bind_users",
        "await query(sql`SELECT id FROM empty_copy_users",
        "await query(sql`SELECT id FROM opt_branch_orders",
        "await query(sql`SELECT id FROM mixed_cond_orders",
    ] {
        let pos = source.find(line_needle).unwrap();
        let query_pos = pos + "await ".len();
        call_starts.insert(query_pos as u32);
    }
    let mut unresolved = std::collections::BTreeSet::new();
    let units = super::super::units::collect(
        &parsed.program,
        &source,
        &TemplateRelationOptions {
            tags: tags.into(),
            ..Default::default()
        },
        None,
        &call_starts,
        &mut unresolved,
    );
    assert_eq!(
        units.trusted_arg_calls.len(),
        3,
        "{units:?}",
        units = units.trusted_arg_calls
    );
    assert_eq!(
        unresolved,
        std::collections::BTreeSet::from([
            (25, super::super::Unresolved::UnreadArgument),
            (29, super::super::Unresolved::UnreadArgument),
        ])
    );
}
