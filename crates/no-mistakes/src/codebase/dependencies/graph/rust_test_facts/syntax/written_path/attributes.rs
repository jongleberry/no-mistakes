//! The paths that attributes give to modules.
use super::{comma, WrittenPath};
use proc_macro2::{TokenStream, TokenTree};

/// Every path that an attribute can give a module, under any condition.
pub(in super::super) fn attribute_paths(attribute: TokenStream) -> Vec<WrittenPath> {
    let tokens: Vec<_> = attribute.into_iter().collect();
    let mut found = Vec::new();
    for argument in tokens.split(comma) {
        match argument {
            [TokenTree::Ident(name), TokenTree::Punct(equals), value @ ..]
                if name == "path" && equals.as_char() == '=' =>
            {
                found.extend(WrittenPath::read(value));
            }
            [TokenTree::Ident(name), TokenTree::Group(arguments)] if name == "cfg_attr" => {
                found.extend(emitted_paths(arguments.stream()));
            }
            _ => {}
        }
    }
    found
}

/// The paths in the arguments of a `cfg_attr`. The first one is the condition.
fn emitted_paths(arguments: TokenStream) -> Vec<WrittenPath> {
    let emitted = arguments.into_iter().skip_while(|token| !comma(token));
    attribute_paths(emitted.skip(1).collect())
}
