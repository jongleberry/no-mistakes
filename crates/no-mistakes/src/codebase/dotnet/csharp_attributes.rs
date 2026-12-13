pub(super) fn collect_attribute_flags(source: &str) -> (bool, bool, bool) {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let tree = parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces a syntax tree");
    let mut is_support = !tree.root_node().has_error();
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
            "attribute" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let raw = &source[name.byte_range()];
                    has_xunit |= is_xunit_test_attribute(raw);
                    if node
                        .parent()
                        .and_then(|list| list.parent())
                        .is_some_and(|owner| owner.kind() == "method_declaration")
                        && is_test_method_attribute(raw)
                    {
                        is_support = false;
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    (has_xunit, has_assembly, is_support)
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

fn is_test_method_attribute(raw: &str) -> bool {
    let name = raw.rsplit(['.', ':']).next().unwrap_or_default().trim();
    matches!(
        name.strip_suffix("Attribute").unwrap_or(name),
        "Fact"
            | "Theory"
            | "Test"
            | "TestCase"
            | "TestCaseSource"
            | "TestMethod"
            | "DataTestMethod"
            | "STATestMethod"
    )
}
