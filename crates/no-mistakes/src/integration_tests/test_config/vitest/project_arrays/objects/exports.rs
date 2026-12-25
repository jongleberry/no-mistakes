use super::super::{function_returns, root_spreads, Ctx, ImportBinding, Options};
use super::object_expressions::imported_binding;
use super::pattern_arrays::sources::add_reexport_holders;
use anyhow::Result;
use oxc_ast::ast::{Declaration, Program, Statement};
use std::path::{Path, PathBuf};

pub(super) struct ProjectBinding {
    // Re-export routes can converge on the same local binding through different export names.
    pub(super) origin: Option<(PathBuf, String)>,
    pub(super) options: Options,
}

impl ProjectBinding {
    /// The module that exports the object again can change it first.
    pub(super) fn passed_on(
        mut self,
        program: &Program<'_>,
        object: &ImportBinding,
        path: &Path,
    ) -> Self {
        add_reexport_holders(&mut self.options, program, object, path);
        self
    }
}

fn unresolved() -> ProjectBinding {
    ProjectBinding {
        origin: None,
        options: function_returns::unresolved_entry(),
    }
}

fn explicit_export(statement: &Statement<'_>, name: &str) -> bool {
    match statement {
        Statement::ExportAllDeclaration(export) => {
            !export.export_kind.is_type()
                && export
                    .exported
                    .as_ref()
                    .is_some_and(|id| crate::ast::module_export_name(id) == name)
        }
        Statement::ExportNamedDeclaration(export) => {
            !export.export_kind.is_type()
                && export.specifiers.iter().any(|item| {
                    !item.export_kind.is_type()
                        && crate::ast::module_export_name(&item.exported) == name
                })
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(vars) if vars.declare => false,
            Declaration::VariableDeclaration(vars) => vars
                .declarations
                .iter()
                .any(|var| var.id.any_binding_identifiers(&mut |id| id.name == name)),
            other => !other.is_typescript_syntax() && other.id().is_some_and(|id| id.name == name),
        },
        _ => false,
    }
}

pub(super) fn exported_star_options(
    program: &Program<'_>,
    exported: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> Result<Option<ProjectBinding>> {
    // Explicit exports shadow stars even when their values are opaque.
    if exported == "default" || program.body.iter().any(|s| explicit_export(s, exported)) {
        return Ok(Some(unresolved()));
    }
    let mut resolved: Option<ProjectBinding> = None;
    for source in root_spreads::star_barrel_sources(program) {
        let import = ImportBinding {
            source: source.into_owned(),
            imported: exported.to_string(),
        };
        let Some(binding) = imported_binding(&import, path, parent, from_spread)? else {
            continue;
        };
        if resolved
            .as_ref()
            .is_some_and(|previous| previous.origin != binding.origin)
        {
            return Ok(Some(unresolved()));
        }
        resolved = Some(binding.passed_on(program, &import, path));
    }
    Ok(resolved)
}
