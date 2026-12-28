//! Recover only unique immutable bindings in their lexical live range.
//! A second binding with the same name invalidates the proof for both.
use super::Bindings;
use crate::prepared::{literal_sql::LiteralSql, rust_sql::literals};
use syn::{ext::IdentExt, spanned::Spanned, Expr, Pat};

#[derive(Default)]
pub(super) struct Locals {
    pub(super) end: usize,
    pub(super) values: std::collections::BTreeMap<String, (std::ops::Range<usize>, LiteralSql)>,
}

impl Bindings {
    pub(super) fn remember(&mut self, local: &syn::Local) {
        let pat = match &local.pat {
            Pat::Type(typed) => &*typed.pat,
            other => other,
        };
        let Pat::Ident(binding) = pat else { return };
        if binding.mutability.is_some() || binding.by_ref.is_some() || binding.subpat.is_some() {
            return;
        }
        let name = binding.ident.unraw().to_string();
        if self.shadows(&name) {
            return;
        }
        if let Some(sql) = local
            .init
            .as_ref()
            .and_then(|init| literals::parse(&init.expr, false))
        {
            let range = local.span().byte_range().end..self.sql.end;
            self.sql.values.insert(name, (range, sql));
        }
    }

    pub(in crate::prepared::rust_sql) fn local_sql(&self, expr: &Expr) -> Option<LiteralSql> {
        let Expr::Path(path) = expr else { return None };
        let name = path.path.get_ident()?.unraw().to_string();
        let (range, sql) = self.sql.values.get(&name)?;
        range
            .contains(&path.span().byte_range().start)
            .then(|| sql.clone())
    }
}
