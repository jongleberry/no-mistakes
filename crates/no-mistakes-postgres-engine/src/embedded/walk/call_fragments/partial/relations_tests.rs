use super::apply_relation_append;
use crate::embedded::{CallSqlFragment, CallSqlFragmentAssembly};

#[test]
fn relation_appends_preserve_their_site_and_only_advance_reachable_prefixes() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/prefix-alternatives.sql",
    ));
    let (base, prior_fragment) = source.trim_end().split_once('\n').unwrap();
    let (prefix, relation) = base.rsplit_once(' ').unwrap();
    let prefix = format!("{prefix} ");
    let relations = [relation.to_owned()];
    let mut trace = super::super::super::BuilderTrace {
        prefix: Some(prefix.clone()),
        fragments: vec![CallSqlFragment {
            sql: prior_fragment.into(),
            line: 1,
            span: (0, prior_fragment.len() as u32),
            context_sql: None,
            append_site: None,
            deferred_append: false,
            assembly: CallSqlFragmentAssembly::Whole,
            source_origins: Default::default(),
            preceding_tokens: None,
            append_owner: None,
        }],
        ..Default::default()
    };

    apply_relation_append(&mut trace, &prefix, &relations, true, 40, 3);
    assert_eq!(trace.prefix.as_deref(), Some(base));
    assert!(trace.alt_prefixes.is_empty());
    assert_eq!(trace.fragments.len(), 2);
    assert_eq!(trace.fragments[1].sql, base);
    assert_eq!(trace.fragments[1].append_site, Some(40));
    assert_eq!(trace.fragments[1].assembly, CallSqlFragmentAssembly::Whole);

    apply_relation_append(&mut trace, &prefix, &relations, false, 50, 4);
    apply_relation_append(&mut trace, &prefix, &relations, false, 60, 5);
    assert_eq!(trace.prefix.as_deref(), Some(base));
    assert_eq!(trace.alt_prefixes, [base]);
    assert_eq!(
        trace.fragments[2..]
            .iter()
            .map(|fragment| (fragment.append_site, fragment.line))
            .collect::<Vec<_>>(),
        [(Some(50), 4), (Some(60), 5)]
    );

    let saturated: Vec<_> = (0..crate::embedded::MAX_EMBEDDED_SQL_VARIANTS)
        .map(|index| format!("{base}_{index}"))
        .collect();
    trace.alt_prefixes.clone_from(&saturated);
    apply_relation_append(&mut trace, &prefix, &relations, false, 70, 6);
    assert_eq!(trace.alt_prefixes, saturated);
    assert_eq!(trace.prefix.as_deref(), Some(base));
}

#[test]
fn duplicate_prefixes_after_a_relation_append_collapse_to_one_query() {
    let base = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/prefix-alternatives.sql",
    ))
    .lines()
    .next()
    .unwrap();
    let (prefix, relation) = base.rsplit_once(' ').unwrap();
    let context = format!("{prefix} ");
    let mut trace = super::super::super::BuilderTrace {
        prefix: Some(context.clone()),
        alt_prefixes: vec![context.clone()],
        ..Default::default()
    };
    super::alternatives::extend(&mut trace, &context, &[relation.into()], 12, 2);
    assert_eq!(trace.prefix.as_deref(), Some(base));
    assert!(trace.alt_prefixes.is_empty());
    assert_eq!(trace.fragments.len(), 1);
    assert_eq!(trace.fragments[0].sql, base);
    assert_eq!(trace.fragments[0].append_site, Some(12));
}
