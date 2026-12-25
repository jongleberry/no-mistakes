//! Parameter types on input handles, read only as far as identifier
//! boundedness needs them.

use syn::Type;

/// Integer and boolean values render as digits or `true`/`false` only, so they
/// cannot inject SQL text; textual and unreadable types stay unbounded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InputType {
    Integer,
    Bool,
    Textual,
    Other,
}

impl InputType {
    pub(super) fn bounded(self) -> bool {
        matches!(self, Self::Integer | Self::Bool)
    }
}

/// Read a parameter type through plain references and `Option` layers. Any
/// shape beyond that stays `Other` and keeps reporting.
pub(super) fn input_type(ty: &Type) -> InputType {
    match ty {
        Type::Reference(reference) => input_type(&reference.elem),
        Type::Path(path) if path.qself.is_none() => {
            let Some(segment) = path.path.segments.last() else {
                return InputType::Other;
            };
            let name = segment.ident.to_string();
            if matches!(
                name.as_str(),
                "i8" | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "isize"
                    | "u8"
                    | "u16"
                    | "u32"
                    | "u64"
                    | "u128"
                    | "usize"
            ) {
                return InputType::Integer;
            }
            match name.as_str() {
                "bool" => InputType::Bool,
                "str" | "String" => InputType::Textual,
                "Option" => option_inner(segment)
                    .map(input_type)
                    .unwrap_or(InputType::Other),
                _ => InputType::Other,
            }
        }
        _ => InputType::Other,
    }
}

fn option_inner(segment: &syn::PathSegment) -> Option<&Type> {
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    if arguments.args.len() != 1 {
        return None;
    }
    match arguments.args.first() {
        Some(syn::GenericArgument::Type(inner)) => Some(inner),
        _ => None,
    }
}
