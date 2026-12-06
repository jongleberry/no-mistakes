pub(super) fn collect_attribute_flags(source: &str) -> (bool, bool) {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let tree = parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces a syntax tree");
    let mut has_xunit = false;
    let mut has_assembly = false;
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "global_attribute" => {
                let mut cursor = node.walk();
                if node
                    .children(&mut cursor)
                    .any(|tok| tok.kind() == "assembly")
                {
                    has_assembly = true;
                }
            }
            "attribute" if !has_xunit => {
                if let Some(name) = node.child_by_field_name("name") {
                    if is_xunit_test_attribute(&source[name.start_byte()..name.end_byte()]) {
                        has_xunit = true;
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    (has_xunit, has_assembly)
}

fn is_xunit_test_attribute(raw_name: &str) -> bool {
    let clean: String = raw_name
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .collect();
    matches!(
        clean.as_str(),
        "Fact"
            | "Theory"
            | "FactAttribute"
            | "TheoryAttribute"
            | "Xunit.Fact"
            | "Xunit.Theory"
            | "Xunit.FactAttribute"
            | "Xunit.TheoryAttribute"
            | "global::Xunit.Fact"
            | "global::Xunit.Theory"
            | "global::Xunit.FactAttribute"
            | "global::Xunit.TheoryAttribute"
    )
}
