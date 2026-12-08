use crate::codebase::postgres::EmbeddedSqlFileFacts;

/// Executor call that owns one prepared statement, shared with policy verdicts.
#[derive(Clone)]
pub(in super::super) struct CallAnchor {
    pub(in super::super) span: (u32, u32),
    pub(in super::super) helper_lines: Vec<u32>,
}

/// One anchor per prepared statement, walking calls the way policy verdicts do.
pub(in super::super) fn call_anchors(
    embedded: &EmbeddedSqlFileFacts,
    statements: usize,
) -> Vec<Option<CallAnchor>> {
    let mut anchors = Vec::with_capacity(statements);
    for (call, span) in embedded.calls.iter().zip(&embedded.call_spans) {
        let helper_lines = embedded
            .imported_call_lines
            .get(span)
            .cloned()
            .unwrap_or_default();
        for version in call.statement_calls() {
            if version.sql_text.is_none() {
                continue;
            }
            if anchors.len() == statements {
                return anchors;
            }
            anchors.push(Some(CallAnchor {
                span: *span,
                helper_lines: helper_lines.clone(),
            }));
        }
    }
    anchors.resize(statements, None);
    anchors
}

pub(in super::super) fn line_span(source: &str, line: usize) -> (u32, u32) {
    let target = line.max(1);
    let mut start = 0usize;
    let mut current = 1usize;
    for (index, byte) in source.bytes().enumerate() {
        if byte != b'\n' {
            continue;
        }
        if current == target {
            return (start as u32, (index + 1) as u32);
        }
        current += 1;
        start = index + 1;
    }
    (start as u32, source.len() as u32)
}
