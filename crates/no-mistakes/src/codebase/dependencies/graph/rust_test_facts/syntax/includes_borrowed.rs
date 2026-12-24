//! What an `include!` that test plans cannot follow can still take from another
//! package. Losing a link is worse than keeping one, so what is unknown is wide.
use super::super::macros::standard_name;
use super::expr_lit_str;
use std::path::PathBuf;
use syn::parse::Parser;
use syn::{Expr, Token};

#[derive(Clone)]
pub(in super::super::super) enum Borrowed {
    /// A path relative to the including file.
    Path(PathBuf),
    /// Any file with this name.
    Name(String),
    /// Any file.
    Any,
}

/// `None` when the file is generated, so it is none of the repository's.
pub(super) fn judge(tokens: &proc_macro2::TokenStream) -> Option<Borrowed> {
    let Ok(expression) = syn::parse2::<Expr>(tokens.clone()) else {
        return Some(Borrowed::Any);
    };
    let mut parts = Parts::default();
    parts.read(&expression);
    if parts.generated {
        return None;
    }
    if !parts.computed {
        return Some(Borrowed::Path(PathBuf::from(parts.literals.concat())));
    }
    let name = parts.literals.last().and_then(|last| {
        let name = last.rsplit('/').next()?;
        let file = name.rsplit_once('.');
        file.is_some_and(|(stem, extension)| !stem.is_empty() && !extension.is_empty())
            .then(|| name.to_string())
    });
    Some(name.map_or(Borrowed::Any, Borrowed::Name))
}

#[derive(Default)]
struct Parts {
    literals: Vec<String>,
    computed: bool,
    generated: bool,
}

impl Parts {
    fn read(&mut self, expression: &Expr) {
        if let Some(literal) = expr_lit_str(expression) {
            self.literals.push(literal);
            return;
        }
        let Expr::Macro(call) = expression else {
            self.computed = true;
            return;
        };
        match standard_name(&call.mac).map(ToString::to_string).as_deref() {
            Some("concat") => {
                let arguments = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
                match arguments.parse2(call.mac.tokens.clone()) {
                    Ok(arguments) => arguments.iter().for_each(|argument| self.read(argument)),
                    Err(_) => self.computed = true,
                }
            }
            Some("env") => {
                let name = syn::parse2::<Expr>(call.mac.tokens.clone()).ok();
                self.generated |=
                    name.as_ref().and_then(expr_lit_str).as_deref() == Some("OUT_DIR");
                self.computed = true;
            }
            _ => self.computed = true,
        }
    }
}
