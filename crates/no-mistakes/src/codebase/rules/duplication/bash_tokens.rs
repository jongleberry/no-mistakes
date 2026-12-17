use super::languages::is_comment_kind;
use no_mistakes_metrics::duplication::{DuplicationTokenKind, SourceToken, TokenEncoder};
use tree_sitter::Node;

/// The Bash grammar omits newline terminators between sibling statements.
/// Project one separator using a real byte in the gap, equivalent to `;`.
pub(super) fn command_separator(
    statement: Node<'_>,
    parent: Option<&str>,
    source: &str,
    encoder: &TokenEncoder,
) -> Option<SourceToken> {
    if !matches!(
        parent?,
        "program"
            | "compound_statement"
            | "subshell"
            | "command_substitution"
            | "process_substitution"
            | "if_statement"
            | "elif_clause"
            | "else_clause"
            | "while_statement"
            | "do_group"
            | "case_item"
    ) || !is_statement(statement.kind())
    {
        return None;
    }
    let mut next = statement.next_sibling()?;
    while is_comment_kind(next.kind()) {
        next = next.next_sibling()?;
    }
    // Explicit separators are visible siblings. Newlines inside an argument
    // or between pieces of a pipeline do not separate sibling statements.
    if !is_statement(next.kind()) {
        return None;
    }
    let end = statement.end_byte();
    let gap = source.as_bytes().get(end..next.start_byte())?;
    let newline = (end + gap.iter().position(|&byte| byte == b'\n')?) as u32;
    Some(encoder.encode(DuplicationTokenKind::Other, ";", newline, newline + 1, false))
}

// Visible subtypes of the grammar's inlined `_statement` rule.
fn is_statement(kind: &str) -> bool {
    matches!(
        kind,
        "redirected_statement"
            | "variable_assignment"
            | "variable_assignments"
            | "command"
            | "declaration_command"
            | "unset_command"
            | "test_command"
            | "negated_command"
            | "for_statement"
            | "c_style_for_statement"
            | "while_statement"
            | "if_statement"
            | "case_statement"
            | "pipeline"
            | "list"
            | "compound_statement"
            | "function_definition"
            | "subshell"
    )
}
