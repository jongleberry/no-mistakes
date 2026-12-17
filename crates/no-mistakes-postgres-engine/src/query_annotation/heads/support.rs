use super::super::{AnnotationHeads, Span};
use super::collect_with_helpers;
use crate::query_annotation::heads::HeadInput;
use crate::EmbeddedSqlOptions;
use no_mistakes_invocation::RepoPath;
use std::path::PathBuf;

fn fixture_path(dir: &str, name: &str) -> PathBuf {
    let root = crate::test_support::rule_fixture_root("postgres-require-query-annotation");
    let dir_path = RepoPath::resolve_os_path(&root, dir);
    RepoPath::resolve_os_path(&dir_path, name)
}
pub(super) fn fixture(name: &str) -> (String, HeadInput, AnnotationHeads) {
    fixture_with_append_candidates(name, false)
}
pub(super) fn fixture_with_append_candidates(
    name: &str,
    append_candidates: bool,
) -> (String, HeadInput, AnnotationHeads) {
    fixture_with_modes(name, append_candidates, false)
}
pub(super) fn fixture_with_effects(name: &str) -> (String, HeadInput, AnnotationHeads) {
    fixture_with_modes(name, false, true)
}
pub(super) fn fixture_with_effects_from(
    dir: &str,
    name: &str,
) -> (String, HeadInput, AnnotationHeads) {
    fixture_in(dir, name, false, true)
}
fn fixture_with_modes(
    name: &str,
    append_candidates: bool,
    collect_helper_heads: bool,
) -> (String, HeadInput, AnnotationHeads) {
    fixture_in("low-heads", name, append_candidates, collect_helper_heads)
}
pub(in crate::query_annotation::heads) fn fixture_in(
    dir: &str,
    name: &str,
    append_candidates: bool,
    collect_helper_heads: bool,
) -> (String, HeadInput, AnnotationHeads) {
    let path = fixture_path(dir, name);
    let source = std::fs::read_to_string(&path).unwrap();
    let (ts, heads) = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        let ts = crate::query_annotation::heads::test_input::prepared(program);
        assert!(ts.module_bindings.is_some());
        let (calls, slots) = executors(&path, &source, program);
        let candidates = if append_candidates {
            calls.iter().copied().collect()
        } else {
            Default::default()
        };
        let heads = collect_with_helpers(
            program,
            &ts,
            calls.into_iter(),
            &candidates,
            true,
            collect_helper_heads,
            &slots,
        );
        (ts, heads)
    })
    .unwrap();
    (source, ts, heads)
}
pub(super) fn recollect(name: &str, ts: &HeadInput) -> AnnotationHeads {
    let path = fixture_path("low-heads", name);
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        let (calls, slots) = executors(&path, &source, program);
        collect_with_helpers(
            program,
            ts,
            calls.into_iter(),
            &Default::default(),
            true,
            false,
            &slots,
        )
    })
    .unwrap()
}
pub(super) fn decisions(source: &str, heads: &AnnotationHeads) -> Vec<(Span, bool)> {
    heads
        .calls
        .iter()
        .filter(|((start, _), _)| {
            let tail = &source[*start as usize..];
            tail.starts_with("read(") || tail.starts_with("read?.(")
        })
        .map(|(span, _)| (*span, heads.accepts(*span)))
        .collect()
}
pub(super) fn assert_markers(source: &str, heads: &AnnotationHeads) -> usize {
    let calls = decisions(source, heads);
    let mut cursor = 0;
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        if let Some((before, expected)) = line.split_once("// low: ") {
            let end = offset + before.len();
            let batch = calls[cursor..]
                .iter()
                .take_while(|(span, _)| span.1 as usize <= end)
                .map(|(_, accepted)| *accepted)
                .collect::<Vec<_>>();
            let expected = expected
                .trim()
                .split(',')
                .map(|value| value.parse::<bool>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(batch, expected, "{line}");
            cursor += batch.len();
        }
        offset += line.len();
    }
    assert_eq!(
        cursor,
        calls.len(),
        "every saved read call has an explicit oracle"
    );
    cursor
}

fn executors(
    path: &std::path::Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> (Vec<Span>, crate::fx::FxHashMap<Span, usize>) {
    let facts = crate::extract_embedded_sql_from_program(
        path,
        program,
        source,
        &EmbeddedSqlOptions::configured("@bench/db", &[]),
    );
    (facts.call_spans, facts.forwarded_sql_slots)
}
