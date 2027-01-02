//! The structs that a Go file declares.
use super::package::{Field, StructFields};
use super::GoCtx;
use tree_sitter::Node;

pub(super) struct StructDecl {
    pub(super) name: String,
    /// The name and the type of each field.
    fields: Vec<(String, String)>,
    pub(super) has_unknown_embedding: bool,
}

pub(super) fn collect_structs(root: Node<'_>, ctx: &GoCtx<'_>) -> Vec<StructDecl> {
    let mut structs = Vec::new();
    let mut cur = root.walk();
    for child in root.named_children(&mut cur) {
        if child.kind() != "type_declaration" {
            continue;
        }
        let mut tcur = child.walk();
        for spec in child.named_children(&mut tcur) {
            if spec.kind() != "type_spec" {
                continue;
            }
            let (Some(name_node), Some(ty_node)) = (
                spec.child_by_field_name("name"),
                spec.child_by_field_name("type"),
            ) else {
                continue;
            };
            if ty_node.kind() != "struct_type" {
                continue;
            }
            let (fields, has_unknown_embedding) = collect_struct_fields(ty_node, ctx);
            structs.push(StructDecl {
                name: ctx.text(name_node).to_owned(),
                fields,
                has_unknown_embedding,
            });
        }
    }
    structs
}

pub(super) fn classify_fields(structs: &[StructDecl], ctx: &GoCtx<'_>) -> StructFields {
    let classify = |(field, ty): &(String, String)| {
        (
            field.clone(),
            Field {
                kind: ctx.classify_type(ty),
                begin: ctx
                    .begin_results
                    .get(super::receivers::base_type(ty))
                    .copied(),
            },
        )
    };
    structs
        .iter()
        .map(|decl| {
            let fields = decl.fields.iter().map(classify).collect();
            (decl.name.clone(), fields)
        })
        .collect()
}

fn collect_struct_fields(struct_node: Node<'_>, ctx: &GoCtx<'_>) -> (Vec<(String, String)>, bool) {
    let mut out = Vec::new();
    let mut has_unknown_embedding = false;
    let mut cur = struct_node.walk();
    for child in struct_node.named_children(&mut cur) {
        if child.kind() != "field_declaration_list" {
            continue;
        }
        let mut fcur = child.walk();
        for field in child.named_children(&mut fcur) {
            if field.kind() != "field_declaration" {
                continue;
            }
            let Some(ty) = field
                .child_by_field_name("type")
                .map(|t| ctx.text(t).to_owned())
            else {
                continue;
            };
            let mut ncur = field.walk();
            let names: Vec<_> = field.children_by_field_name("name", &mut ncur).collect();
            has_unknown_embedding |= names.is_empty() && !super::types::is_transaction(&ty, ctx);
            for name in names {
                out.push((ctx.text(name).to_owned(), ty.clone()));
            }
        }
    }
    (out, has_unknown_embedding)
}
