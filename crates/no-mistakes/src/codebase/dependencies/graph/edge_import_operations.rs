use super::{ExtractedImport, ImportKind};

pub(super) fn for_each_import_operation(
    import: &ExtractedImport,
    mut visit: impl FnMut(&ExtractedImport),
) {
    visit(import);
    if let Some(type_import) = import.mixed_type_operation() {
        visit(&type_import);
    }
}

pub(super) fn import_kind_for_type_only(is_type_only: bool) -> ImportKind {
    if is_type_only {
        ImportKind::Type
    } else {
        ImportKind::Static
    }
}
