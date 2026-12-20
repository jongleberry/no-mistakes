use super::ExtractedImport;

pub(super) fn for_each_import_operation(
    import: &ExtractedImport,
    mut visit: impl FnMut(&ExtractedImport),
) {
    visit(import);
    if let Some(type_import) = import.mixed_type_operation() {
        visit(&type_import);
    }
}
