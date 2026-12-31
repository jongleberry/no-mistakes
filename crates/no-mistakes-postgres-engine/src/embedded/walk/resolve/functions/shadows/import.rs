use super::super::super::super::super::options::TrustedSqlTag;
use super::super::super::super::super::tags::matches_trusted_sql_import;
use super::TagShadows;
use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind};

const TRUSTED_SQL_TAG_MODULE: &str = "sql-template-strings";

/// Record whether an import is a configured tag or a rebinding of that name.
///
/// A default import or `{ default as local }` from `sql-template-strings` is
/// the trusted tag under whatever local name the file used. A named `sql`
/// import from that module is trusted only when the local name is still
/// `sql` in any casing; a rename to a different word is not that binding.
/// A configured `trustedSqlTags` named import is trusted under its local
/// name, including a rename. A namespace import is the module object, so a
/// local `sql` there remains untrusted. Any other `sql`-spelled import is a
/// shadow: the source module is not a configured tag.
pub(super) fn record_import(
    import: &ImportDeclaration<'_>,
    shadows: &mut TagShadows,
    trusted_sql_tags: &[TrustedSqlTag],
) {
    if import.import_kind == ImportOrExportKind::Type {
        return;
    }
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
    let trusted = source == TRUSTED_SQL_TAG_MODULE;
    let possible_tag =
        source.starts_with('.') || trusted_sql_tags.iter().any(|tag| tag.module == source);
    for specifier in specifiers {
        if matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named)
            if named.import_kind == ImportOrExportKind::Type)
        {
            continue;
        }
        // A namespace has its own configured member paths. An unrelated
        // export on the same module is not evidence of a fragment.
        if possible_tag
            && !matches!(
                specifier,
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)
            )
        {
            shadows
                .imported
                .possible_tags
                .insert(specifier.name().to_string());
        }
        record_specifier(specifier, trusted, &source, trusted_sql_tags, shadows);
    }
}

fn record_specifier(
    specifier: &ImportDeclarationSpecifier<'_>,
    trusted: bool,
    source: &str,
    trusted_sql_tags: &[TrustedSqlTag],
    shadows: &mut TagShadows,
) {
    match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(named) => {
            let local = named.local.name.as_str();
            shadows.bindings.insert(local.to_owned());
            let imported = no_mistakes_ts_facts::ast::module_export_name(&named.imported);
            let mut member = false;
            for path in
                crate::embedded::tags::local_members(source, &imported, local, trusted_sql_tags)
            {
                shadows.imported.insert_imported(path);
                member = true;
            }
            if matches_trusted_sql_import(source, imported.as_ref(), trusted_sql_tags) {
                if trusted {
                    shadows.imported.insert_template_strings(local.to_string());
                } else {
                    shadows.imported.insert_imported(local.to_string());
                }
                return;
            }
            if trusted && imported.as_ref() == "default" {
                shadows.imported.insert_template_strings(local.to_string());
                return;
            }
            if trusted && imported.as_ref() == "sql" && local.eq_ignore_ascii_case("sql") {
                shadows.imported.insert_template_strings(local.to_string());
                return;
            }
            if !member {
                shadow_sql_local(local, shadows);
            }
        }
        ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
            let local = default.local.name.as_str();
            shadows.bindings.insert(local.to_owned());
            if trusted {
                shadows.imported.insert_template_strings(local.to_string());
                return;
            }
            shadow_sql_local(local, shadows);
        }
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
            // The namespace is a module object. Its individual members
            // follow the separate namespace constant lookup.
            let local = namespace.local.name.as_str();
            shadows
                .imported
                .record_namespace(local, source, trusted_sql_tags);
            shadow_sql_local(local, shadows);
        }
    }
}

fn shadow_sql_local(local: &str, shadows: &mut TagShadows) {
    if super::is_trusted_tag_name(local) || matches!(local, "console" | "JSON" | "Boolean") {
        shadows.names.insert(local.to_string());
    }
}
