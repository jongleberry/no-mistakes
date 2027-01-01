use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use no_mistakes_rule_kernel::syntax::has_syntax_error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, OnceLock};
use tree_sitter::{Node, Parser};

type PortLines = (Vec<usize>, bool);
pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<PortLines>>>;

impl SourceStore {
    #[doc(hidden)]
    pub fn native_port_lines(&self, path: &Path, source: &str) -> PortLines {
        let slot = once_lock_slot(self.ports.get_or_init(DashMap::new), path.to_path_buf());
        slot.get_or_init(|| collect(path, source)).clone()
    }
}

fn collect(path: &Path, source: &str) -> PortLines {
    let grammar = match path.extension().and_then(|s| s.to_str()) {
        Some("rs") => tree_sitter_rust::LANGUAGE,
        Some("cs") => tree_sitter_c_sharp::LANGUAGE,
        _ => tree_sitter_swift::LANGUAGE,
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar.into())
        .expect("compatible socket source grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (vec![], false);
    };
    let root = tree.root_node();
    let mut stack = vec![root];
    let mut lines = Vec::new();
    while let Some(node) = stack.pop() {
        let hit = match node.kind() {
            "object_creation_expression" => listener(node, source),
            "call_expression" if node.child_by_field_name("function").is_some() => {
                rust_bind(node, source)
            }
            "call_expression" => swift_bind(node, source),
            _ => false,
        };
        if hit {
            lines.push(node.start_position().row + 1);
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    (
        lines,
        !has_syntax_error(root) || binds_recovered(path, root, source),
    )
}

// Recovery can leave a bind inside ERROR without any call node, or insert a
// missing token inside its arguments. Only use text to locate candidates in
// damaged trees. Definite findings always come from the parsed calls above.
fn binds_recovered(path: &Path, root: Node<'_>, source: &str) -> bool {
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
            if has_syntax_error(node) {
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

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|n| !n.is_extra())
        .collect()
}

fn listener(node: Node<'_>, source: &str) -> bool {
    let Some(ty) = node.child_by_field_name("type") else {
        return false;
    };
    if !matches!(
        &source[ty.byte_range()],
        "TcpListener" | "System.Net.Sockets.TcpListener"
    ) {
        return false;
    }
    let Some(args) = node.child_by_field_name("arguments") else {
        return false;
    };
    let args = children(args);
    args.iter().enumerate().any(|(i, arg)| {
        let parts = children(*arg);
        let port = match parts.as_slice() {
            [name, value] if &source[name.byte_range()] == "port" => value,
            [value] if i + 1 == args.len() => value,
            _ => return false,
        };
        literal_zero(*port, source)
    })
}

fn rust_bind(node: Node<'_>, source: &str) -> bool {
    let Some(function) = node.child_by_field_name("function") else {
        return false;
    };
    let mut path = source[function.byte_range()].rsplit("::");
    if path.next() != Some("bind") || !matches!(path.next(), Some("TcpListener" | "UdpSocket")) {
        return false;
    }
    let Some(args) = node.child_by_field_name("arguments") else {
        return false;
    };
    let addresses = children(args);
    let [address] = addresses.as_slice() else {
        return false;
    };
    match address.kind() {
        "tuple_expression" => {
            matches!(children(*address).as_slice(), [_, port] if literal_zero(*port, source))
        }
        "string_literal" => source[address.byte_range()].ends_with(":0\""),
        _ => false,
    }
}

fn swift_bind(node: Node<'_>, source: &str) -> bool {
    let parts = children(node);
    let [callee, suffix] = parts.as_slice() else {
        return false;
    };
    if !source[callee.byte_range()].ends_with(".bind") {
        return false;
    }
    let Some(args) = suffix.named_child(0) else {
        return false;
    };
    let arguments = children(args);
    let [host, port] = arguments.as_slice() else {
        return false;
    };
    matches!(children(*host).as_slice(), [label, _] if &source[label.byte_range()] == "host")
        && matches!(children(*port).as_slice(), [label, value] if &source[label.byte_range()] == "port" && literal_zero(*value, source))
}

// The grammar validates the digits and separators. Only Rust socket tuples
// accept a u16 suffix. An identifier or computed expression is never a literal.
fn literal_zero(node: Node<'_>, source: &str) -> bool {
    if !matches!(
        node.kind(),
        "integer_literal" | "hex_literal" | "bin_literal" | "oct_literal"
    ) {
        return false;
    }
    let raw = &source[node.byte_range()];
    let number = raw.strip_suffix("u16").unwrap_or(raw);
    let digits = match number.as_bytes() {
        [b'0', b'x' | b'X' | b'b' | b'B' | b'o', rest @ ..] => rest,
        bytes => bytes,
    };
    digits.contains(&b'0') && digits.iter().all(|byte| matches!(byte, b'0' | b'_'))
}
