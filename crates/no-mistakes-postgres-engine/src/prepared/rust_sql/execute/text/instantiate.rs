use super::super::scope::Handle;
use super::{expression, Part, Source, Text, ALTERNATIVE_LIMIT};
use std::collections::BTreeMap;
use syn::Expr;

impl Text {
    /// Substitute the caller's arguments for unbounded parameter holes, per
    /// alternative. Multi-alternative arguments multiply the result the same
    /// way `append` does, capped at the alternative limit.
    pub(in crate::prepared::rust_sql::execute) fn instantiate(
        &self,
        scopes: &[BTreeMap<String, Handle>],
        args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>,
        bindings: &crate::prepared::rust_sql::bindings::Bindings,
        locals: &[crate::prepared::rust_sql::bindings::Bindings],
    ) -> Self {
        let mut out = Self {
            alternatives: Vec::new(),
            overflowed: self.overflowed,
            // A dropped composition keeps its parameters unsubstituted.
            unbounded: self.may_hide_origin(),
        };
        for alternative in &self.alternatives {
            let mut built = Self::default();
            for part in alternative {
                match part {
                    Part::Literal(literal) => built.append(Self::literal(literal)),
                    Part::Bind(identity) => {
                        let mut binds = Self::default();
                        binds.push_bind(identity.clone());
                        built.append(binds);
                    }
                    Part::Hole(Source::Parameter {
                        index,
                        bounded: false,
                        ..
                    }) => {
                        let replacement = args
                            .iter()
                            .nth(*index)
                            .map(|arg| expression(scopes, arg, bindings, locals))
                            .unwrap_or_else(Self::unknown);
                        built.append(replacement);
                    }
                    Part::Hole(source) => {
                        built.append(Self::from_parts(vec![Part::Hole(source.clone())]));
                    }
                }
            }
            built.overflowed = built.overflowed || self.overflowed;
            out.union(&built);
            if out.alternatives.len() >= ALTERNATIVE_LIMIT && out.overflowed {
                break;
            }
        }
        out
    }
}
