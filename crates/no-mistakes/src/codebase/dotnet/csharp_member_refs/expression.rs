use super::super::csharp_type_shape::CSharpTypeShape;
use super::typed_bindings::TypedBindings;
use std::rc::Rc;
use tree_sitter::Node;

// Both a direct access and a var initializer get the same syntactic type.
// Keep predefined keywords distinct from ordinary source names such as String.
pub(super) fn expression_shape<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &TypedBindings<'a>,
) -> Option<Rc<CSharpTypeShape>> {
    let ty = match node.kind() {
        "predefined_type" | "nullable_type" | "array_type" => node,
        "object_creation_expression"
        | "cast_expression"
        | "default_expression"
        | "array_creation_expression" => node.child_by_field_name("type")?,
        "as_expression" => node.child_by_field_name("right")?,
        "implicit_array_creation_expression" => {
            let initializer = super::legacy::first_named(node)?;
            let mut cursor = initializer.walk();
            let mut elements = initializer
                .named_children(&mut cursor)
                .filter(|n| !n.is_extra());
            let element = |n| super::value_shape::value_shape(n, source, bindings);
            let first = element(elements.next()?)?;
            if !elements.all(|n| element(n).as_ref() == Some(&first)) {
                return None;
            }
            let mut array = Rc::unwrap_or_clone(first);
            array.array_rank += 1;
            return Some(Rc::new(array));
        }
        "typeof_expression" => {
            return Some(Rc::new(CSharpTypeShape {
                qualifier: Some("System".to_owned()),
                ..CSharpTypeShape::simple("Type")
            }));
        }
        _ => return primitive(node, source).map(|name| Rc::new(CSharpTypeShape::simple(name))),
    };
    bindings.type_shape(ty, source)
}

fn primitive(node: Node<'_>, source: &str) -> Option<&'static str> {
    let node = if node.kind() == "prefix_unary_expression"
        && node
            .child(0)
            .is_some_and(|op| matches!(op.kind(), "-" | "+"))
    {
        super::legacy::first_named(node)?
    } else {
        node
    };
    let text = &source[node.byte_range()];
    Some(match node.kind() {
        "string_literal"
        | "verbatim_string_literal"
        | "raw_string_literal"
        | "interpolated_string_expression" => "string",
        "character_literal" => "char",
        "boolean_literal" => "bool",
        "sizeof_expression" => "int",
        "invocation_expression"
            if node
                .child_by_field_name("function")
                .is_some_and(|name| &source[name.byte_range()] == "nameof") =>
        {
            "string"
        }
        "integer_literal" => integer_type(text)?,
        "real_literal" => match text.as_bytes().last()? {
            b'f' | b'F' => "float",
            b'm' | b'M' => "decimal",
            _ => "double",
        },
        _ => return None,
    })
}

// Tree-sitter supplies a complete integer token. Its suffix limits the
// candidate types and its value chooses the first one that fits.
fn integer_type(text: &str) -> Option<&'static str> {
    let digits = text.trim_end_matches(['u', 'U', 'l', 'L']);
    let suffix = &text[digits.len()..];
    let unsigned = suffix.contains(['u', 'U']);
    let long = suffix.contains(['l', 'L']);
    let (digits, radix) = if let Some(hex) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        (hex, 16)
    } else if let Some(binary) = digits
        .strip_prefix("0b")
        .or_else(|| digits.strip_prefix("0B"))
    {
        (binary, 2)
    } else {
        (digits, 10)
    };
    let value = u64::from_str_radix(&digits.replace('_', ""), radix).ok()?;
    Some(if !unsigned && !long && i32::try_from(value).is_ok() {
        "int"
    } else if !long && u32::try_from(value).is_ok() {
        "uint"
    } else if !unsigned && i64::try_from(value).is_ok() {
        "long"
    } else {
        "ulong"
    })
}
