use no_mistakes_core::codebase::check_facts::{
    sql_source_prerequisites::source_failed, CheckFileFacts,
};
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_postgres_engine::check_analysis::{locate, BindingSource, Bindings};
use std::path::Path;

pub(super) use locate::Located;
#[cfg(test)]
pub(super) use locate::MAX_REEXPORT_HOPS;
pub(super) type Locator<'a, R> = locate::Locator<'a, R, BindingFiles<'a>>;

#[repr(transparent)]
pub(crate) struct BindingFiles<'a>(pub(crate) &'a FileIdMap<CheckFileFacts>);

impl BindingSource for BindingFiles<'_> {
    fn bindings(&self, path: &Path) -> Option<Bindings<'_>> {
        let facts = &self.0.get(path)?.ts;
        Some(Bindings {
            exported_bindings: &facts.exported_bindings,
            imported_bindings: &facts.imported_bindings,
            star_reexport_specifiers: &facts.star_reexport_specifiers,
        })
    }

    fn source_failed(&self, path: &Path) -> bool {
        source_failed(self.0, path)
    }

    fn note_resolution(&self) {
        if let Some(observer) = no_mistakes_core::diagnostics::current() {
            observer.increment("postgres.embedded.helper_resolutions", 1);
        }
    }
}
