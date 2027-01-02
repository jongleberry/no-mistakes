use super::records::{classify_declaration, collect_const_declarators, record_named};
use super::visibility::{self, has_modifier, is_accessible};
use super::{member_types, CSharpDeclarations, DeclSink};
use tree_sitter::{Node, Tree};

pub(in super::super) fn extract_csharp_declarations<'tree>(
    tree: &'tree Tree,
    source: &'tree str,
    mut member_scan: Option<&mut Vec<Node<'tree>>>,
) -> CSharpDeclarations {
    let mut uses = visibility::LocalUses::default();
    let mut sink = DeclSink {
        type_model: member_scan.is_some(),
        ..Default::default()
    };
    let mut has_extension = false;
    let root = tree.root_node();
    let root_hidden = process_declaration_node(
        root,
        source,
        None,
        &mut sink,
        &mut has_extension,
        member_scan.as_deref_mut(),
        &mut uses,
    );
    let mut stack = vec![(root, root.named_child_count() as u32, root_hidden)];

    while let Some((parent, remaining, inherited)) = stack.last_mut() {
        if *remaining == 0 {
            stack.pop();
            continue;
        }
        *remaining -= 1;
        let Some(child) = parent.named_child(*remaining) else {
            continue;
        };
        let child_hidden = process_declaration_node(
            child,
            source,
            *inherited,
            &mut sink,
            &mut has_extension,
            member_scan.as_deref_mut(),
            &mut uses,
        );
        let children = child.named_child_count() as u32;
        if children != 0 {
            stack.push((child, children, child_hidden));
        }
    }

    sink.visibility.retain_local_uses(&sink.records, &uses);
    CSharpDeclarations {
        has_extension,
        visibility: sink.visibility,
        records: sink.records,
        member_owners: sink.member_owners,
        type_declarations: sink.type_declarations,
        member_types: sink.member_types,
        mask_ranges: sink.mask_ranges,
    }
}

fn process_declaration_node<'tree>(
    node: Node<'tree>,
    source: &'tree str,
    mut hidden: Option<usize>,
    sink: &mut DeclSink,
    has_extension: &mut bool,
    member_scan: Option<&mut Vec<Node<'tree>>>,
    uses: &mut visibility::LocalUses<'tree>,
) -> Option<usize> {
    let syntax = node.kind();
    uses.record(node, source);
    if super::super::csharp_member_refs::is_typed_declaration(syntax)
        || matches!(
            syntax,
            "member_access_expression"
                | "conditional_access_expression"
                | "method_declaration"
                | "variable_declaration"
                | "query_expression"
                | "foreach_statement"
                | "using_directive"
        )
    {
        if let Some(scan) = member_scan {
            scan.push(node);
        }
    }
    if !*has_extension
        && matches!(
            syntax,
            "method_declaration" | "constructor_declaration" | "local_function_statement"
        )
    {
        *has_extension =
            super::super::csharp_invocations::MethodShape::parse(node, source).extension;
    }
    if matches!(
        syntax,
        "namespace_declaration" | "file_scoped_namespace_declaration"
    ) {
        if let Some(name) = node.child_by_field_name("name") {
            sink.mask_ranges.push(name.byte_range());
        }
    }
    if let Some((kind, priority, mask)) = classify_declaration(syntax, node, source) {
        if priority == 0 {
            hidden = hidden.or_else(|| visibility::private_owner(node, source));
        }
        record_named(node, source, kind, priority, mask, hidden, sink);
    }
    if sink.type_model && matches!(syntax, "field_declaration" | "property_declaration") {
        member_types::record(node, source, sink);
    }
    if syntax == "field_declaration"
        && is_accessible(node, source)
        && has_modifier(node, source, "const")
    {
        collect_const_declarators(node, source, hidden, sink);
    }
    hidden
}
