//! Whether a C# file uses a PostgreSQL driver.
use tree_sitter::Node;

/// Looks for names, not only `using`: a `global using` or an implicit one is in another file.
pub(super) fn names_driver(root: Node<'_>, src: &[u8]) -> bool {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let text = || node.utf8_text(src).unwrap_or("");
        let is_driver = match node.kind() {
            "identifier" => text().contains("Npgsql") || text() == "DbDataSource",
            "qualified_name" => text() == "System.Data.Common",
            _ => false,
        };
        if is_driver {
            return true;
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    false
}
