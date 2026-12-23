//! An unquoted here-document runs the command substitutions in its body, and
//! the grammar does not parse all of them.

use super::{scan_at, unparsed, Context, Hit, Node, Script, MAX_NESTED_DEPTH};
use crate::download_integrity::words::expansion_char_end;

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
    let mut index = 0;
    while index < chars.len() {
        let (start, end, next) = match (chars[index], chars.get(index + 1)) {
            // A backslash keeps the next character literal.
            ('\\', _) => {
                index += 2;
                continue;
            }
            ('`', _) => {
                let Some(length) = chars[index + 1..].iter().position(|ch| *ch == '`') else {
                    break;
                };
                (index + 1, index + 1 + length, index + 2 + length)
            }
            // `$((` is arithmetic; a substitution inside it is found next.
            ('$', Some('(')) if chars.get(index + 2) != Some(&'(') => {
                let after = expansion_char_end(&chars, index);
                (index + 2, after.saturating_sub(1).max(index + 2), after)
            }
            _ => {
                index += 1;
                continue;
            }
        };
        let line = first + chars[..start].iter().filter(|ch| **ch == '\n').count();
        if script.depth >= MAX_NESTED_DEPTH {
            hits.push(unparsed(line + 1));
            return;
        }
        let inner: String = chars[start..end].iter().collect();
        let inherited = script.functions.available_at(body);
        scan_at(
            &inner,
            Context {
                env: script.env_before(body.start_byte()),
                // The command pass skips here-document bodies.
                read: false,
                ..script.context.clone()
            },
            inherited,
            line,
            script.depth + 1,
            hits,
        );
        index = next;
    }
}
