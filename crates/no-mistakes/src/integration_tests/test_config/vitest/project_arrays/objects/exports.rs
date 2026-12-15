use super::super::{Ctx, ImportBinding, Options};
use super::object_expressions::imported_options_from;
use anyhow::Result;
use oxc_ast::ast::{Program, Statement};
use std::path::Path;

pub(super) fn exported_star_options(
    program: &Program<'_>,
    exported: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> Result<Option<Options>> {
    let mut resolved = None;
    for statement in &program.body {
        let Statement::ExportAllDeclaration(export) = statement else {
            continue;
        };
        if export.export_kind.is_type() || export.exported.is_some() {
            continue;
        }
        let import = ImportBinding {
            source: crate::ast::js_literal(&export.source).into_owned(),
            imported: exported.to_string(),
        };
        let Some(options) = imported_options_from(&import, path, parent, from_spread)? else {
            continue;
        };
        if resolved.is_some() {
            return Ok(None);
        }
        resolved = Some(options);
    }
    Ok(resolved)
}
