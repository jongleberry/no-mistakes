//! Settling the result of a call of an imported function.

use super::frame::{embedded, Frame};
use crate::codebase::postgres::embedded::helpers::{
    split::with_origin_entry, FragmentArg, HelperSummary, LookupCall, ReturnKind,
};
use crate::codebase::postgres::SiteArg;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    /// A project call must have readable returns. Only an external package
    /// outside the configured SQL tag modules defaults to scalar data.
    pub(super) fn settle_imported_call(
        &mut self,
        name: &str,
        args: &[SiteArg],
        resolved: &[SiteArg],
    ) -> SiteArg {
        let file = self.file.clone();
        let Some((origin, local)) = self.shared.find(&file, name, None) else {
            return self.external_call(&file, name);
        };
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return SiteArg::Hidden;
        };
        if let Some(HelperSummary::Static(sql)) = embedded.exported_helpers.get(&local) {
            // A placeholder stands for a bind only after its argument is
            // settled. A spliced fragment could change the lock inventory.
            if sql
                .sql
                .contains(crate::codebase::postgres::embedded::INTERNAL_PLACEHOLDER)
                && Self::may_forward_fragment(args, resolved)
            {
                return SiteArg::Hidden;
            }
            let sql = with_origin_entry(sql.clone()).with_source_file(&origin);
            return SiteArg::Fragment(FragmentArg(Box::new(sql)));
        }
        if matches!(
            embedded.function_return_fragments.get(&local),
            Some(ReturnKind::Primitive | ReturnKind::Scalar)
        ) && !Self::may_forward_fragment(args, resolved)
        {
            SiteArg::ProvenScalar
        } else {
            SiteArg::Hidden
        }
    }

    fn may_forward_fragment(args: &[SiteArg], resolved: &[SiteArg]) -> bool {
        args.iter().zip(resolved).any(|(arg, value)| {
            value.holds_fragment()
                || value.holds_hidden()
                || matches!(value, SiteArg::Builder)
                || (arg.holds_imported() && !value.is_data())
        })
    }

    pub(super) fn lookup_data(
        &mut self,
        file: &Path,
        name: &str,
        member: Option<&str>,
        depth: u8,
    ) -> bool {
        if depth >= crate::codebase::postgres::MAX_CALL_DEPTH {
            return false;
        }
        let Some((origin, local)) = self.shared.find(file, name, member) else {
            return matches!(self.external_call(file, name), SiteArg::ProvenScalar);
        };
        let Some(facts) = embedded(self.shared, self.options, &origin) else {
            return false;
        };
        match facts.function_return_fragments.get(&local) {
            Some(ReturnKind::Scalar | ReturnKind::Primitive) => true,
            Some(ReturnKind::Generated(name)) => self.primitive_return(&origin, name),
            Some(ReturnKind::Lookup { delegate, inputs }) => {
                inputs.iter().all(|input| {
                    matches!(self.external_call(&origin, input), SiteArg::ProvenScalar)
                }) && delegate
                    .as_ref()
                    .is_none_or(|next| self.lookup_data(&origin, next, None, depth + 1))
            }
            _ => false,
        }
    }

    // A query column or generated primitive in a fresh return literal
    // cannot forward the caller's other inputs, such as a transaction.
    pub(super) fn independent_field(&mut self, file: &Path, call: &LookupCall) -> bool {
        let Some(field) = &call.field else {
            return false;
        };
        let Some((origin, local)) = self.shared.find(file, &call.name, call.member.as_deref())
        else {
            return false;
        };
        let Some(ReturnKind::Fields(fields)) = embedded(self.shared, self.options, &origin)
            .and_then(|facts| facts.function_return_fragments.get(&local))
        else {
            return false;
        };
        match fields.get(field) {
            Some(None) => true,
            Some(Some(name)) => self.primitive_return(&origin, name),
            None => false,
        }
    }

    // A local const can outlive other calls. Only a primitive result
    // rules out later property mutation through an alias.
    fn primitive_return(&mut self, from: &Path, name: &str) -> bool {
        let Some((origin, local)) = self.shared.find(from, name, None) else {
            return false;
        };
        matches!(
            embedded(self.shared, self.options, &origin)
                .and_then(|facts| facts.function_return_fragments.get(&local)),
            Some(ReturnKind::Primitive)
        )
    }

    pub(super) fn external_call(&mut self, file: &Path, name: &str) -> SiteArg {
        let Some(binding) = self.shared.files.get(file).and_then(|facts| {
            facts
                .ts
                .imported_bindings
                .iter()
                .find(|binding| binding.local == name && !binding.is_type_only)
        }) else {
            return SiteArg::Hidden;
        };
        let source = &binding.specifier;
        if source.starts_with('.')
            || self.shared.locator.target(source, file).is_some()
            || self
                .options
                .trusted_sql_tags
                .iter()
                .any(|tag| tag.module == *source)
        {
            SiteArg::Hidden
        } else {
            SiteArg::ProvenScalar
        }
    }
}
