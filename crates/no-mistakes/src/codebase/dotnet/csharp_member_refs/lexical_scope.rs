use std::ops::Range;
use tree_sitter::Node;

pub(super) fn lexical_scope(node: Node<'_>, member: bool) -> Range<usize> {
    let mut current = Some(node);
    while let Some(item) = current {
        if matches!(node.kind(), "declaration_pattern" | "recursive_pattern")
            && matches!(item.kind(), "switch_section" | "switch_expression_arm")
        {
            return item.byte_range();
        }
        if member
            && matches!(
                item.kind(),
                "class_declaration"
                    | "struct_declaration"
                    | "interface_declaration"
                    | "record_declaration"
            )
        {
            return item.byte_range();
        }
        if matches!(
            item.kind(),
            "block"
                | "catch_clause"
                | "extension_declaration"
                | "indexer_declaration"
                | "compilation_unit"
                | "for_statement"
                | "foreach_statement"
                | "method_declaration"
                | "constructor_declaration"
                | "local_function_statement"
                | "lambda_expression"
                | "anonymous_method_expression"
        ) {
            return item.byte_range();
        }
        current = item.parent();
    }
    node.byte_range()
}
