//! Recovery metadata scoped to the current cached program callback.
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Default)]
pub(super) struct Diagnostic {
    offset: Option<usize>,
    imports: Option<Arc<[(String, String)]>>,
}

impl Diagnostic {
    pub(super) fn new(offset: Option<usize>, parsed: &crate::ast::ParserReturn<'_>) -> Self {
        // A fatal error replaces the AST with an empty program. OXC retains
        // imports parsed before the error in its separate module record.
        let imports = parsed
            .module_record
            .as_ref()
            .filter(|_| parsed.fatal_error)
            .map(|record| {
                use oxc_syntax::module_record::ImportImportName;
                record
                    .import_entries
                    .iter()
                    .filter(|entry| !entry.is_type)
                    .filter_map(|entry| {
                        let name = match &entry.import_name {
                            ImportImportName::Name(name) => name.name.to_string(),
                            ImportImportName::Default(_) => "default".to_owned(),
                            _ => return None,
                        };
                        Some((entry.module_request.name.to_string(), name))
                    })
                    .collect()
            });
        Self { offset, imports }
    }
}

thread_local! {
    static CURRENT: RefCell<Diagnostic> = const { RefCell::new(Diagnostic { offset: None, imports: None }) };
}

pub(super) struct Restore(Diagnostic);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.replace(std::mem::take(&mut self.0));
    }
}

/// Only meaningful inside a recovered-program callback.
pub fn current_diagnostic_offset() -> Option<usize> {
    CURRENT.with_borrow(|diagnostic| diagnostic.offset)
}

pub fn failed_imports() -> Option<Arc<[(String, String)]>> {
    CURRENT.with_borrow(|diagnostic| diagnostic.imports.clone())
}

pub(super) fn scope(diagnostic: &Diagnostic) -> Restore {
    Restore(CURRENT.replace(diagnostic.clone()))
}
