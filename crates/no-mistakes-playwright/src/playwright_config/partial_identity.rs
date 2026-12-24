use super::writes::ImportContext;
use no_mistakes_ts_analysis::source_access::{read_prepared_or_open, SourceAccess};
use std::path::Path;

pub fn config_name_with_sources(path: &Path, sources: &dyn SourceAccess) -> Option<String> {
    // The caller reports why this config failed to load.
    // ast-grep-ignore: no-discarded-source-read
    let source = read_prepared_or_open(Some(sources), path).ok()?;
    let imports = Some(ImportContext {
        path,
        sources: Some(sources),
    });
    crate::ast::with_program(path, &source, |program, source| {
        stable_name(program, source, imports)
    })
    .ok()
    .flatten()
}

pub(super) fn stable_name(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    imports: Option<ImportContext<'_>>,
) -> Option<String> {
    use super::ast_nav::{default_export_object, lookup, top_level_object_bindings, Property};
    let mut bindings = top_level_object_bindings(program);
    if super::writes::filter_writes_in_file(program, &mut bindings, true, imports).opaque {
        return None;
    }
    let (object, false) = default_export_object(program, &bindings)? else {
        return None;
    };
    let Property::Value(property, _) = lookup(object, &bindings, "name") else {
        return None;
    };
    super::literals::optional_string(&property.value, source)
}
