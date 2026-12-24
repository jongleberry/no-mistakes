use std::path::Path;
use std::sync::LazyLock;
use tree_sitter::Node;

// Recovery can leave a bind inside ERROR without any call node, or insert a
// missing token inside its arguments. Only use text to locate candidates in
// damaged trees. Definite findings always come from the parsed calls above.
pub(super) fn binds_recovered(path: &Path, root: Node<'_>, source: &str) -> bool {
    // Comments are legal between the callee and its argument list.
    const GAP: &str = r"(?:\s|/\*(?:[^*]|\*+[^*/])*\*+/|//[^\n]*\n)";
    static LISTENER: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(&format!(
            r"\bnew{GAP}+(?:System\.Net\.Sockets\.)?TcpListener{GAP}*(?:\(|\z)"
        ))
        .unwrap()
    });
    static RUST: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(&format!(
            r"\b(?:TcpListener|UdpSocket)::bind{GAP}*(?:\(|\z)"
        ))
        .unwrap()
    });
    static SWIFT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(&format!(r"\.bind{GAP}*(?:\(|\z)")).unwrap());

    let pattern = match path.extension().and_then(|s| s.to_str()) {
        Some("cs") => &LISTENER,
        Some("rs") => &RUST,
        _ => &SWIFT,
    };
    // Keep the final newline out of an EOF match so a trailing line
    // comment still contains the entire candidate.
    pattern.find_iter(source.trim_end()).all(|candidate| {
        let mut current = root.named_descendant_for_byte_range(candidate.start(), candidate.end());
        while let Some(node) = current {
            if node.has_error() {
                return false;
            }
            // C# can parse an object creation without an argument list
            // even when the enclosing statement is truncated.
            if matches!(
                node.kind(),
                "object_creation_expression" | "call_expression"
            ) {
                return candidate.as_str().ends_with('(');
            }
            if matches!(
                node.kind(),
                "comment" | "line_comment" | "block_comment" | "multiline_comment"
            ) || node.kind().ends_with("string_literal")
            {
                return true;
            }
            current = node.parent();
        }
        false
    })
}
