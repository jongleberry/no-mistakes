use super::ImportKind;
use oxc_ast::ast::{
    ExportFromDeclaration, ExportSpecifier, ImportDeclaration, ImportDeclarationSpecifier,
};

pub(super) fn import_declaration_kind_and_mix(
    import: &ImportDeclaration<'_>,
) -> (ImportKind, bool) {
    if import.import_kind.is_type()
        || all_named_specifiers_are_type(import.specifiers.as_deref().map(|v| &**v))
    {
        return (ImportKind::Type, false);
    }
    (
        ImportKind::Static,
        any_named_specifier_is_type(import.specifiers.as_deref().map(|v| &**v)),
    )
}

pub(super) fn export_named_declaration_kind_and_mix(
    export: &ExportFromDeclaration<'_>,
) -> (ImportKind, bool) {
    if export.export_kind.is_type() || all_export_specifiers_are_type(&export.specifiers) {
        return (ImportKind::Type, false);
    }
    (
        ImportKind::Static,
        export.specifiers.iter().any(|s| s.export_kind.is_type()),
    )
}

fn all_named_specifiers_are_type(specifiers: Option<&[ImportDeclarationSpecifier<'_>]>) -> bool {
    let Some(specifiers) = specifiers else {
        return false;
    };
    !specifiers.is_empty()
        && specifiers.iter().all(|spec| {
            matches!(
                spec,
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type()
            )
        })
}

fn any_named_specifier_is_type(specifiers: Option<&[ImportDeclarationSpecifier<'_>]>) -> bool {
    specifiers.is_some_and(|specifiers| {
        specifiers.iter().any(|spec| {
            matches!(
                spec,
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type()
            )
        })
    })
}

fn all_export_specifiers_are_type(specifiers: &[ExportSpecifier<'_>]) -> bool {
    !specifiers.is_empty() && specifiers.iter().all(|s| s.export_kind.is_type())
}
