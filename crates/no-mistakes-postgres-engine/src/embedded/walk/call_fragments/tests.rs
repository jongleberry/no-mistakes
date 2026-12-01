use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::path::Path;

#[test]
fn inline_append_relation_empty_args_and_closed_type_edges() {
    let source = r#"import { query } from "@example/db";
import sql from "sql-template-strings";
const SINGLE = ["wide"] as const;
const ALIAS_SINGLE = SINGLE;
type SingleTable = (typeof ALIAS_SINGLE)[number];
type Pair = "wide" | "narrow";
type BadNumType = 1;
const BAD_TUPLE_NUM: [1] = [1];
const BAD_TUPLE_OPT: [a?: "wide"] = [];
const BAD_TUPLE_STR: [string] = ["wide"];
const BAD_TUPLE_REST: [...string[]] = [];
const BAD_CONST_ARR = [1] as const;
type FromBadNum = (typeof BAD_TUPLE_NUM)[number];
type FromBadOpt = (typeof BAD_TUPLE_OPT)[number];
type FromBadStr = (typeof BAD_TUPLE_STR)[number];
type FromBadRest = (typeof BAD_TUPLE_REST)[number];
type FromBadArr = (typeof BAD_CONST_ARR)[number];
type FromQualified = (typeof ns.TABLES)[number];

export function run(
  single: SingleTable,
  pair: Pair,
  numUnion: 1 | 2,
  badNum: FromBadNum,
  badOpt: FromBadOpt,
  badStr: FromBadStr,
  badRest: FromBadRest,
  badArr: FromBadArr,
  badQual: FromQualified,
  dynTail: string,
  qParam: any,
  memberObj: { table: SingleTable; direct: (typeof SINGLE)[number] },
) {
  const q1 = sql`SELECT * FROM `;
  query(q1.append().append(single).append(dynTail));

  const q2 = sql`SELECT * FROM `;
  q2.append(sql`wide`);
  query(q2.append(dynTail));

  query(qParam.append(sql`SELECT * FROM wide`));
  query(unknownBuilder.append(sql`SELECT * FROM wide`));

  let q3 = `UPDATE ${pair} SET a = 1`;
  q3 += " WHERE id = 1";
  q3 += " RETURNING *";
  q3 += dynTail;
  query(q3);

  query(`SELECT id FROM wide WHERE note = '${memberObj.table}' AND other = '${memberObj.direct}'`);
  query(`SELECT * FROM ${numUnion}`);
  query(`SELECT * FROM ${badNum}`);
  query(`SELECT * FROM ${badOpt}`);
  query(`SELECT * FROM ${badStr}`);
  query(`SELECT * FROM ${badRest}`);
  query(`SELECT * FROM ${badArr}`);
  query(`SELECT * FROM ${badQual}`);
}"#;
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(Path::new("src/edge.ts"), source, &options);
    let frags: Vec<_> = facts.call_fragments.values().flatten().collect();
    assert!(frags.iter().any(|f| f.sql.contains("SELECT * FROM wide")));
    assert!(frags.iter().any(|f| f.sql.contains("RETURNING *")
        && f.context_sql.as_deref() == Some("UPDATE wide SET a = 1 WHERE id = 1")));
    assert!(frags.iter().any(|f| f.sql.contains("RETURNING *")
        && f.context_sql.as_deref() == Some("UPDATE narrow SET a = 1 WHERE id = 1")));
    assert!(facts.calls.iter().all(|c| c
        .sql_text
        .as_deref()
        .is_none_or(|s| !s.contains("note = 'wide'"))));
}

#[test]
fn nested_identifier_appends_do_not_extend_the_outer_query() {
    let source = include_str!("../../../../../../test-cases/rules/postgres-no-offset/fixture/assembled-fragment-context/query.ts");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(Path::new("src/query.ts"), source, &options);
    let function = source.find("export function deferredIdentifier").unwrap();
    let query = function + source[function..].find("query(q)").unwrap();
    let span = facts
        .call_spans
        .iter()
        .find(|&&(start, _)| start as usize == query)
        .unwrap();
    let fragments = &facts.call_fragments[span];
    assert!(fragments.iter().any(|fragment| fragment.sql == "entries"));
    assert!(fragments.iter().all(|fragment| {
        !fragment.sql.starts_with("SELECT id FROM retired_entries")
            && !fragment.sql.starts_with("SELECT id FROM ignored_entries")
    }));
}

#[test]
fn trailing_recovery_does_not_change_the_builder_prefix() {
    use super::trace::{extend_prefix, BuilderTrace};
    use crate::embedded::{CallSqlFragment, CallSqlFragmentAssembly};

    let sql = include_str!(
        "../../../../../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/prefix-alternatives.sql"
    );
    let (base, other) = sql.trim_end().split_once('\n').unwrap();
    let fragment = |sql: &str, context: Option<&str>, assembly| CallSqlFragment {
        sql: sql.into(),
        line: 1,
        span: (0, sql.len() as u32),
        context_sql: context.map(str::to_owned),
        append_site: Some(0),
        deferred_append: false,
        assembly,
        source_origins: Default::default(),
        preceding_tokens: None,
        append_owner: None,
    };
    let trailing = fragment(other, Some(base), CallSqlFragmentAssembly::TrailingPiece);
    let mut trace = BuilderTrace::from_fragments(vec![
        fragment(base, None, CallSqlFragmentAssembly::Whole),
        trailing.clone(),
    ]);
    assert_eq!(trace.prefix.as_deref(), Some(base));
    extend_prefix(&mut trace, std::slice::from_ref(&trailing), true);
    assert_eq!(trace.prefix.as_deref(), Some(base));

    let mut trace = BuilderTrace {
        alt_prefixes: vec![base.into(), other.into()],
        ..Default::default()
    };
    let suffix = fragment(sql, Some(base), CallSqlFragmentAssembly::Whole);
    extend_prefix(&mut trace, &[suffix.clone(), suffix, trailing], true);
    assert_eq!(
        trace.alt_prefixes,
        [format!("{base}{sql}"), other.to_owned()]
    );

    let over_budget = sql.repeat(super::MAX_PREFIX_BYTES / sql.len() + 1);
    let bounded = BuilderTrace::from_fragments(vec![
        fragment(&over_budget, None, CallSqlFragmentAssembly::Whole),
        fragment(base, None, CallSqlFragmentAssembly::TrailingPiece),
    ]);
    assert!(bounded.prefix.is_none());
    assert!(bounded.alt_prefixes.is_empty());
}
