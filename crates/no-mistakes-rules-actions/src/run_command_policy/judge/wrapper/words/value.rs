use tree_sitter::Node;

/// The value of a literal word after quote removal, or `None` when it cannot
/// be told from the source.
pub(super) fn of(node: Node<'_>, source: &str) -> Option<String> {
    let text = &source[node.byte_range()];
    // GitHub replaces the expression before Bash reads the word.
    if text.contains("${{") {
        return None;
    }
    let mut cursor = node.walk();
    match node.kind() {
        "command_name" => of(node.named_child(0)?, source),
        "word" | "number" => Some(unescape(text, |_| true)),
        "raw_string" => Some(text.strip_prefix('\'')?.strip_suffix('\'')?.to_string()),
        "string" => {
            if node
                .named_children(&mut cursor)
                .any(|child| child.kind() != "string_content")
            {
                return None;
            }
            let body = text.strip_prefix('"')?.strip_suffix('"')?;
            // A backslash before a newline stays: the script reads it the same.
            Some(unescape(body, |next| {
                matches!(next, '"' | '\\' | '$' | '`')
            }))
        }
        "concatenation" => node
            .children(&mut cursor)
            .map(|child| of(child, source))
            .collect(),
        _ => None,
    }
}

fn unescape(text: &str, escapes: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match chars.peek() {
            Some(&next) if ch == '\\' && escapes(next) => {
                out.push(next);
                chars.next();
            }
            _ => out.push(ch),
        }
    }
    out
}
