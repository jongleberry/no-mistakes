use tree_sitter::{Node, Parser};

// The tokenizer indexes characters, while tree-sitter reports byte offsets.
// Keep walking the original script so substitutions inside arrays still run
// through their own command scan, with their original line numbers.
pub(super) fn assignment_mask(script: &str) -> Vec<bool> {
    if !script.contains("=(") {
        return Vec::new();
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(script, None).expect("Bash syntax tree");
    let mut bytes = vec![false; script.len()];
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if is_array(node) {
            bytes[node.byte_range()].fill(true);
        } else {
            pending.extend(node.named_children(&mut node.walk()));
        }
    }
    script.char_indices().map(|(i, _)| bytes[i]).collect()
}

fn is_array(node: Node<'_>) -> bool {
    node.kind() == "variable_assignment"
        && !node.has_error()
        && node
            .child_by_field_name("value")
            .is_some_and(|value| value.kind() == "array")
}

impl super::Tok<'_> {
    pub(super) fn in_array(&self) -> bool {
        self.array_words
            .get(self.index.saturating_sub(1))
            .copied()
            .unwrap_or(false)
    }
}
