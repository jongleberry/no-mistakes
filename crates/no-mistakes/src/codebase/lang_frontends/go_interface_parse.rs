//! Helpers for parsing Go interface signatures, receivers, and embedded structs.
use super::{children, retention_sort, text, EmbedTarget, Method};
use tree_sitter::Node;

pub(super) fn primitive(name: &str) -> bool {
    matches!(
        name,
        "bool"
            | "string"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "uintptr"
            | "float32"
            | "float64"
            | "complex64"
            | "complex128"
            | "byte"
            | "rune"
            | "error"
    )
}

fn types(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    if node.kind() == "type_identifier" {
        return Some(vec![text(node, source).to_owned()]);
    }
    if node.kind() != "parameter_list" {
        return None;
    }
    let mut result = Vec::new();
    for param in children(node) {
        if param.kind() != "parameter_declaration" {
            return None;
        }
        let ty = param.child_by_field_name("type")?;
        if ty.kind() != "type_identifier" {
            return None;
        }
        let count = param
            .children_by_field_name("name", &mut param.walk())
            .count()
            .max(1);
        result.extend(std::iter::repeat_n(text(ty, source).to_owned(), count));
    }
    Some(result)
}

pub(super) fn method(node: Node<'_>, source: &str) -> Option<Method> {
    let name = text(node.child_by_field_name("name")?, source);
    if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    Some(Method {
        name: name.into(),
        parameters: types(node.child_by_field_name("parameters")?, source)?,
        results: match node.child_by_field_name("result") {
            Some(n) => types(n, source)?,
            None => vec![],
        },
    })
}

pub(super) fn receiver(node: Node<'_>, source: &str) -> Option<(String, bool)> {
    let list = node.child_by_field_name("receiver")?;
    let mut ty = children(list).first()?.child_by_field_name("type")?;
    if ty.kind() == "pointer_type" {
        ty = ty.named_child(0)?;
    }
    let generic = ty.kind() == "generic_type";
    if generic {
        ty = ty.child_by_field_name("type")?;
    }
    (ty.kind() == "type_identifier").then(|| (text(ty, source).to_owned(), generic))
}

pub(super) fn interface_method_names<'a>(
    ty: Node<'a>,
    source: &'a str,
) -> impl Iterator<Item = String> + 'a {
    children(ty)
        .into_iter()
        .filter_map(move |n| retention_sort::field(n, "name", source).map(str::to_owned))
}

pub(super) fn record_embeds(
    owner: &str,
    ty: Node<'_>,
    source: &str,
    out: &mut Vec<(String, EmbedTarget)>,
) {
    let Some(list) = children(ty)
        .into_iter()
        .find(|n| n.kind() == "field_declaration_list")
    else {
        return;
    };
    for field in children(list) {
        if field.kind() != "field_declaration" || field.child_by_field_name("name").is_some() {
            continue;
        }
        let Some(mut ft) = field.child_by_field_name("type") else {
            continue;
        };
        if ft.kind() == "pointer_type" {
            let Some(inner) = ft.named_child(0) else {
                out.push((owner.to_owned(), EmbedTarget::Opaque));
                continue;
            };
            ft = inner;
        }
        if ft.kind() == "generic_type" {
            let Some(inner) = ft.child_by_field_name("type") else {
                out.push((owner.to_owned(), EmbedTarget::Opaque));
                continue;
            };
            ft = inner;
        }
        let target = match ft.kind() {
            "type_identifier" => EmbedTarget::Local(text(ft, source).to_owned()),
            "qualified_type" => match (
                retention_sort::field(ft, "package", source),
                retention_sort::field(ft, "name", source),
            ) {
                (Some(pkg), Some(name)) => EmbedTarget::Qualified(pkg.to_owned(), name.to_owned()),
                _ => EmbedTarget::Opaque,
            },
            _ => EmbedTarget::Opaque,
        };
        out.push((owner.to_owned(), target));
    }
}
