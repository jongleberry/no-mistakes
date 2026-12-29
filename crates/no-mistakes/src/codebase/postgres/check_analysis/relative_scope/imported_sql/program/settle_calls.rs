//! Settling the result of a call of an imported function.

use super::frame::{embedded, Frame};
use crate::codebase::postgres::embedded::helpers::{
    split::with_origin_entry, FragmentArg, HelperSummary,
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
        if embedded.function_return_fragments.get(&local)
            == Some(&crate::codebase::postgres::embedded::helpers::ReturnKind::Scalar)
            && !Self::may_forward_fragment(args, resolved)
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
        use crate::codebase::postgres::embedded::helpers::ReturnKind;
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
            Some(ReturnKind::Scalar) => true,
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
