//! An unquoted here-document runs the command substitutions in its body, and
//! the grammar does not parse all of them.

use super::order::Runs;
use super::{scan_at, Context, Hit, Node, Script, MAX_NESTED_DEPTH};
use crate::download_integrity::words::next_substitution;

pub(super) fn scan(script: &Script<'_>, body: Node<'_>, hits: &mut Vec<Hit>) {
    let source = script.text;
    let quoted = body.parent().is_some_and(|redirect| {
        let mut cursor = redirect.walk();
        let found = redirect.named_children(&mut cursor).any(|child| {
            child.kind() == "heredoc_start"
                && source[child.byte_range()].contains(['\'', '"', '\\'])
        });
        found
    });
    if quoted {
        return;
    }
    let chars: Vec<char> = source[body.byte_range()].chars().collect();
    let first = script.line_offset + body.start_position().row;
    let (mut index, mut seen, mut line) = (0, 0, first);
    while let Some(found) = next_substitution(&chars, index) {
        // An unclosed backtick has nothing to read.
        if !found.closed && found.body.is_empty() {
            return;
        }
        line += chars[seen..found.start]
            .iter()
            .filter(|ch| **ch == '\n')
            .count();
        seen = found.start;
        if script.depth >= MAX_NESTED_DEPTH {
            script.unparsed(line + 1, hits);
            return;
        }
        let inherited = script.functions.available_at(body);
        let mut env = script.env_before(body.start_byte());
        env.mark_assigned(&script.assigned_runner_vars);
        let runs = scan_at(
            &found.body,
            Context {
                env,
                ..script.context.clone()
            },
            inherited,
            line,
            script.depth + 1,
            hits,
        );
        script.order.add(body, Runs::Subshell(Box::new(runs)));
        index = found.next;
    }
}
