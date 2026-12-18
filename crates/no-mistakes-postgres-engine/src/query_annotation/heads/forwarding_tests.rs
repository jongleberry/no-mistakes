use super::tests::{collect_with_helpers, support};
use super::{AnnotationHeads, HeadProof};
use crate::EmbeddedSqlOptions;
use std::path::Path;

fn proof_at_line(source: &str, heads: &super::AnnotationHeads, line: u32) -> HeadProof {
    let line_start = source
        .split_inclusive('\n')
        .take((line - 1) as usize)
        .map(str::len)
        .sum::<usize>();
    let text = &source[line_start..];
    let call_start = line_start + text.len() - text.trim_start().len();
    let matching = heads
        .calls
        .iter()
        .filter(|((start, _), _)| *start as usize == call_start)
        .map(|(_, proof)| *proof)
        .collect::<Vec<_>>();
    assert_eq!(matching.len(), 1, "line {line}: {matching:?}");
    matching[0]
}

#[test]
fn forwarded_call_heads_use_the_forwarded_sql_argument() {
    let (source, _, heads) =
        support::fixture_in("low-prefix-provenance", "prefixes.mts", true, false);
    let expected = [
        (12, HeadProof::Literal),
        (17, HeadProof::Unproven),
        (22, HeadProof::Literal),
        (27, HeadProof::Missing),
        (31, HeadProof::Literal),
        (34, HeadProof::Literal),
        (35, HeadProof::Missing),
        (38, HeadProof::Literal),
        (41, HeadProof::Literal),
        (42, HeadProof::Missing),
    ];
    for (line, proof) in expected {
        assert_eq!(proof_at_line(&source, &heads, line), proof, "line {line}");
    }
}

fn inline_heads(source: &str) -> AnnotationHeads {
    no_mistakes_ts_facts::ast::with_program(Path::new("forwarding.mts"), source, |program, _| {
        let ts = crate::query_annotation::heads::test_input::prepared(program);
        let facts = crate::extract_embedded_sql_from_program(
            Path::new("forwarding.mts"),
            program,
            source,
            &EmbeddedSqlOptions::configured("@bench/db", &[]),
        );
        let slots = facts.forwarded_sql_slots.clone();
        let calls = facts.call_spans;
        let candidates = calls.iter().copied().collect();
        collect_with_helpers(
            program,
            &ts,
            calls.into_iter(),
            &candidates,
            true,
            false,
            &slots,
        )
    })
    .unwrap()
}

#[test]
fn forwarded_append_chains_keep_the_receiver_prefix_proof() {
    for (annotation, proof) in [
        ("/* scan */ ", HeadProof::Literal),
        ("", HeadProof::Missing),
    ] {
        let source = format!(
            r#"import sql from "sql-template-strings";
import {{ read }} from "@bench/db";
declare const limit: number;
function forward(tx, statement) {{ return tx(statement); }}
forward(read, sql`{annotation}SELECT id FROM items`.append(sql` LIMIT ${{limit}}`));
"#
        );
        let heads = inline_heads(&source);
        assert_eq!(proof_at_line(&source, &heads, 5), proof, "{source}");
    }
}

#[test]
fn rejected_forwarding_never_uses_the_first_argument_as_the_sql_head() {
    for annotation in ["/* scan */ ", ""] {
        let source = format!(
            r#"import sql from "sql-template-strings";
import {{ read }} from "@bench/db";
function reverse(statement, tx) {{ return tx(statement); }}
reverse(sql`{annotation}SELECT id FROM items`, read, "extra");
"#
        );
        let heads = inline_heads(&source);
        assert_eq!(
            proof_at_line(&source, &heads, 4),
            HeadProof::Unproven,
            "{source}"
        );
    }
}

#[test]
fn shadowed_executor_alias_keeps_its_own_sql_argument() {
    let source = r#"import { read } from "@bench/db";
function forward(tx, statement) { return tx(statement); }
function shadowed() {
  const forward = read;
  forward("/* list */ SELECT 1");
}
shadowed();
"#;
    let heads = inline_heads(source);
    assert_eq!(proof_at_line(source, &heads, 5), HeadProof::Literal);
}

#[test]
fn forwarded_inline_append_with_opaque_suffix_keeps_trusted_tag_proof() {
    let source = r#"import sql from "sql-template-strings";
import { read } from "@bench/db";
declare const suffix: unknown;
function forward(tx, statement) { return tx(statement); }
forward(read, sql`/* scan */ SELECT 1`.append(suffix));
"#;
    let heads = inline_heads(source);
    assert_eq!(proof_at_line(source, &heads, 5), HeadProof::Literal);
}

#[test]
fn shadowed_forwarder_never_borrows_the_forwarder_sql_slot() {
    let source = r#"import { read } from "@bench/db";
declare const runtimeSql: string;
function forward(tx, statement) { return tx(statement); }
function shadowed() {
  const forward = read;
  forward(runtimeSql, "/* list */ SELECT 1");
}
shadowed();
"#;
    let heads = inline_heads(source);
    assert_eq!(proof_at_line(source, &heads, 6), HeadProof::Unproven);
}
