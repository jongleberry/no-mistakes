#[test]
fn union_masks_nested_conditional_directives_and_keeps_positions() {
    let source = "#if DEBUG\nclass A {}\n#else\nclass B {}\n#endif\n";
    let analyzed = crate::analyze(source);
    assert_eq!(analyzed.source.len(), source.len());
    assert!(analyzed.source.contains("class A {}"));
    assert!(analyzed.source.contains("class B {}"));
    assert!(!analyzed.source.contains("#if DEBUG"));
}

#[test]
fn guards_cover_else_and_negated_conditions() {
    let source = "#if !(HELPER)\nusing X = One;\n#elif true\nusing X = Two;\n#else\nusing X = Three;\n#endif\n";
    let analyzed = crate::analyze(source);
    let one = source.find("One").unwrap();
    let two = source.find("Two").unwrap();
    let three = source.find("Three").unwrap();
    assert_eq!(analyzed.guards_at(one), [("HELPER".to_owned(), false)]);
    assert_eq!(
        analyzed.guards_at(two),
        [("HELPER".to_owned(), true), ("true".to_owned(), true)]
    );
    assert_eq!(
        analyzed.guards_at(three),
        [("HELPER".to_owned(), true), ("true".to_owned(), false)]
    );
}

#[test]
fn directives_inside_multiline_strings_are_not_masked() {
    let source = "class X { string s = $@\"\n#if DEBUG\n\"; }\n#if DEBUG\nclass A {}\n#endif\n";
    let analyzed = crate::analyze(source);
    assert!(analyzed.source.contains("#if DEBUG\n\"; }"));
    assert!(!analyzed.source.contains("#if DEBUG\nclass A"));
}

#[test]
fn source_without_conditionals_stays_borrowed() {
    let source = "class A {}\n";
    let analyzed = crate::analyze(source);
    assert!(matches!(analyzed.source, std::borrow::Cow::Borrowed(_)));
    assert_eq!(analyzed.guards_at(2), Vec::<(String, bool)>::new());
}

#[test]
fn nested_and_comment_like_lines_keep_their_real_meaning() {
    let source =
        "/*\n#if DEBUG\n*/\n#if OUTER\n#if (INNER)\nclass A {}\n#endif\n#endif\n#ifDEBUG\n#endif\n";
    let analyzed = crate::analyze(source);
    assert!(analyzed.source.contains("#if DEBUG"));
    assert!(analyzed.source.contains("#ifDEBUG"));
    let class = source.find("class A").unwrap();
    assert_eq!(
        analyzed.guards_at(class),
        [("OUTER".to_owned(), true), ("INNER".to_owned(), true),]
    );
}

#[test]
fn comments_and_empty_regions_are_covered_without_false_guards() {
    let source = "#if EMPTY\n#endif\n#if DEBUG // explanation\nclass A {}\n";
    let analyzed = crate::analyze(source);
    let class = source.find("class A").unwrap();
    assert_eq!(analyzed.guards_at(class), [("DEBUG".to_owned(), true)]);
}

#[test]
fn union_tree_contains_complete_declarations_from_both_branches() {
    let source = "#if DEBUG\nclass A {}\n#else\nclass B {}\n#endif\n";
    let tree = crate::parse_union(source).unwrap();
    assert!(!tree.root_node().has_error());
    let mut kinds = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "class_declaration" {
            kinds.push(node.start_position().row);
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    assert_eq!(kinds, [3, 1]);
}

#[test]
fn define_and_undef_lines_are_masked_and_mark_the_file_as_local() {
    let source = "#define OUTER\nclass A {}\n#undef OUTER\n";
    let analyzed = crate::analyze(source);
    assert_eq!(analyzed.source.len(), source.len());
    assert!(!analyzed.source.contains("#define"));
    assert!(!analyzed.source.contains("#undef"));
    assert!(analyzed.source.contains("class A {}"));
    assert!(analyzed.has_local_symbols());
}

#[test]
fn conditional_access_context_distinguishes_initial_and_nested_calls() {
    let source = "class C {\n  void M(Service? service) {\n    service?.Send();\n    service?.Pipeline.Deliver();\n    service?.First()?.Second();\n  }\n}\n";
    let tree = crate::parse_union(source).unwrap();
    let mut invocations = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "invocation_expression" {
            invocations.push(node);
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    let invocation = |text: &str| {
        invocations
            .iter()
            .copied()
            .find(|node| &source[node.byte_range()] == text)
            .unwrap_or_else(|| panic!("missing invocation {text}"))
    };
    for (text, start) in [
        (".Send()", source.find("service?.Send").unwrap()),
        (
            ".Pipeline.Deliver()",
            source.find("service?.Pipeline").unwrap(),
        ),
    ] {
        let context = crate::conditional_access_context(invocation(text)).unwrap();
        assert_eq!(context.nearest.start_byte(), start, "{text}");
        assert_eq!(context.outermost.start_byte(), start, "{text}");
    }
    let nested_start = source.find("service?.First").unwrap();
    let first = crate::conditional_access_context(invocation(".First()")).unwrap();
    assert_eq!(first.nearest.start_byte(), nested_start);
    assert_eq!(first.outermost.start_byte(), nested_start);
    let second = crate::conditional_access_context(invocation(".Second()")).unwrap();
    assert_eq!(
        second.nearest.start_byte(),
        source.find(".First()").unwrap()
    );
    assert_eq!(second.outermost.start_byte(), nested_start);
}

#[test]
fn conditional_ranges_intersect_partial_and_full_nodes() {
    let source = "class C { void M() {\n#if DEBUG\nOne();\n#else\nTwo();\n#endif\nAfter();\n} }\n";
    let analyzed = crate::analyze(source);
    let one = source.find("One();").unwrap();
    let two = source.find("Two();").unwrap();
    let after = source.find("After();").unwrap();
    assert!(analyzed.has_conditional_code(one..one + 5));
    assert!(analyzed.has_conditional_code(one - 2..one + 5));
    assert!(analyzed.has_conditional_code(two..two + 5));
    assert!(!analyzed.has_conditional_code(after..after + 7));
    let group = analyzed.overlapping_conditional_groups(one..one + 5);
    assert!(group.iter().any(|range| range.contains(&one)));
    assert!(group.iter().any(|range| range.contains(&two)));
    assert!(!group.iter().any(|range| range.contains(&after)));
}

#[test]
fn incompatible_preprocessor_branches_use_the_clean_grammar_tree() {
    let source = "public class C {\n  public int Limit()\n#if DEBUG\n  { return 1; }\n#else\n  => 2;\n#endif\n}\n";
    let tree = crate::parse_union(source).unwrap();
    assert!(!tree.root_node().has_error());
}

#[test]
fn damaged_trees_keep_their_error_for_caller_policy() {
    let tree = crate::parse_union("public class Broken {").unwrap();
    assert!(tree.root_node().has_error());
}
