//! Settling the result of a call of an imported function.

use super::frame::{embedded, Frame};
use crate::codebase::postgres::embedded::helpers::{
    split::with_origin_entry, FragmentArg, HelperSummary,
};
use crate::codebase::postgres::SiteArg;
use std::path::{Path, PathBuf};

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Frame<'_, '_, '_, R> {
    /// A direct imported call is scalar until its project export is shown to
    /// return a fragment. External packages keep the scalar reading they had
    /// before, including inside a destructured object argument; the configured
    /// SQL tag module is the one external source that may produce SQL and
    /// therefore fails closed.
    pub(super) fn settle_imported_call(&mut self, name: &str, _args: &[SiteArg]) -> SiteArg {
        let file = self.file.clone();
        let tag_module = self.imported_from_tag_module(&file, name);
        let Some((origin, local)) = self.shared.find(&file, name, None) else {
            return self.external_call(tag_module);
        };
        if origin == file {
            return SiteArg::Scalar;
        }
        let Some(embedded) = embedded(self.shared, self.options, &origin) else {
            return self.external_call(tag_module);
        };
        if let Some(HelperSummary::Static(sql)) = embedded.exported_helpers.get(&local) {
            let sql = with_origin_entry(sql.clone()).with_source_file(&origin);
            return SiteArg::Fragment(FragmentArg(Box::new(sql)));
        }
        if let Some(fragment) = embedded.function_return_fragments.get(&local) {
            return if *fragment {
                SiteArg::Hidden
            } else {
                SiteArg::ProvenScalar
            };
        }
        SiteArg::Scalar
    }

    fn external_call(&self, tag_module: bool) -> SiteArg {
        if tag_module {
            SiteArg::Hidden
        } else {
            SiteArg::ProvenScalar
        }
    }

    fn imported_from_tag_module(&self, file: &Path, name: &str) -> bool {
        self.shared.files.get(file).is_some_and(|facts| {
            facts.ts.imported_bindings.iter().any(|binding| {
                binding.local == name
                    && self
                        .options
                        .trusted_sql_tags
                        .iter()
                        .any(|tag| tag.module == binding.specifier)
            })
        })
    }
}
