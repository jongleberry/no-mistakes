// no-mistakes-disable-file test-correspondence: integration coverage spans the query annotation forwarding modules
use super::super::{AnnotationHeads, HeadProof};
use super::{collect_with_helpers, support};
use crate::EmbeddedSqlOptions;
use std::path::Path;

fn proof_at(source: &str, heads: &AnnotationHeads, needle: &str, occurrence: usize) -> HeadProof {
    let mut offset = 0;
    let mut start = None;
    for _ in 0..=occurrence {
        let found = offset + source[offset..].find(needle).unwrap();
        start = Some(found);
        offset = found + needle.len();
    }
    let start = start.unwrap() as u32;
    *heads
        .calls
        .iter()
        .find(|((call_start, _), _)| *call_start == start)
        .unwrap_or_else(|| panic!("{needle} occurrence {occurrence} must have a head proof"))
        .1
}

#[test]
fn conditional_opaque_append_closure_and_parameter_forwarding_prove_heads() {
    let (source, _, heads) =
        support::fixture_in("low-forwarded-provenance", "annotation.mts", false, true);
    let expected = [
        ("read(statement)", 0, HeadProof::Literal),
        ("read(statement)", 1, HeadProof::Unproven),
        ("read(statement)", 2, HeadProof::Literal),
        ("read(statement)", 3, HeadProof::Literal),
        ("read(statement)", 4, HeadProof::Unproven),
        ("read(statement.text", 0, HeadProof::Literal),
        ("read(statement.text", 1, HeadProof::Unproven),
        ("write(statement, { query })", 0, HeadProof::Literal),
        ("write(statement, { query })", 1, HeadProof::Missing),
        ("write(statement, { query })", 2, HeadProof::Literal),
        ("forwardExtra(read", 0, HeadProof::Unproven),
        ("forwardSpread(read", 0, HeadProof::Unproven),
    ];
    for (needle, occurrence, proof) in expected {
        assert_eq!(
            proof_at(&source, &heads, needle, occurrence),
            proof,
            "{needle}"
        );
    }
}

fn inline_heads(source: &str) -> AnnotationHeads {
    no_mistakes_ts_facts::ast::with_program(Path::new("parameter.mts"), source, |program, _| {
        let ts = crate::query_annotation::heads::test_input::prepared(program);
        let facts = crate::extract_embedded_sql_from_program(
            Path::new("parameter.mts"),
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
fn parameter_forwarding_rejects_unclosed_or_indirect_shapes() {
    let cases = [
        (
            "delayed entry execution",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) {
  await Promise.resolve();
  await write(statement, {});
}
forward(sql`/* delayed */ SELECT TRUE`);
"#,
        ),
        (
            "a second executor application",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) {
  await write(statement, {});
  await write(statement, {});
}
forward(sql`/* repeated */ SELECT TRUE`);
"#,
        ),
        (
            "a retained parameter reference",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
declare const retain: (value: unknown) => void;
async function forward(statement) {
  await write(statement, {});
  retain(statement);
}
forward(sql`/* retained */ SELECT TRUE`);
"#,
        ),
        (
            "an escaped function reference",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) { await write(statement, {}); }
const escaped = forward;
forward(sql`/* escaped */ SELECT TRUE`);
"#,
        ),
        (
            "an exported function",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
export async function forward(statement) { await write(statement, {}); }
forward(sql`/* exported */ SELECT TRUE`);
"#,
        ),
        (
            "an optional parameter",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement?) { await write(statement, {}); }
forward(sql`/* optional */ SELECT TRUE`);
"#,
        ),
        (
            "an extra caller argument",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) { await write(statement, {}); }
forward(sql`/* extra */ SELECT TRUE`, "extra");
"#,
        ),
        (
            "a spread caller argument",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) { await write(statement, {}); }
forward(sql`/* spread */ SELECT TRUE`, ...[]);
"#,
        ),
        (
            "an implicit arguments escape",
            r#"import sql from "sql-template-strings";
import { write } from "@bench/db";
async function forward(statement) {
  await write(statement, {});
  if (Math.random() > -1) arguments.callee("SELECT TRUE");
}
forward(sql`/* arguments */ SELECT TRUE`);
"#,
        ),
        (
            "an unproven caller argument",
            r#"import { write } from "@bench/db";
declare const opaque: unknown;
async function forward(statement) { await write(statement, {}); }
forward(opaque);
"#,
        ),
    ];
    for (name, source) in cases {
        let heads = inline_heads(source);
        assert_eq!(
            proof_at(source, &heads, "write(statement", 0),
            HeadProof::Unproven,
            "{name}"
        );
    }
}
