//! Export and local-callable resolution with fallback guesses kept apart from concrete matches.
use super::{is_relative_specifier, ResolvedExportTarget};
use crate::held_client::model::{ArgExpr, CallableKey, FileId, ProjectProjection};
use rustc_hash::FxHashSet;

pub(in crate::held_client) fn resolve_repo_export(
    project: &ProjectProjection,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<ResolvedExportTarget> {
    resolve_repo_export_inner(project, file_id, export_name, visited).map(|(target, _)| target)
}

/// Returns `(target, is_guess)` so fallback guesses from unread `export *` or
/// unresolved relative re-exports never compete with a concrete sibling export.
fn resolve_repo_export_inner(
    project: &ProjectProjection,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<(ResolvedExportTarget, bool)> {
    if !visited.insert((file_id, format!("export:{export_name}"))) {
        return None;
    }
    let file = project.file(file_id);
    if let Some(export) = file
        .exports
        .iter()
        .find(|e| !e.is_type_only && e.exported == export_name)
    {
        if let Some(reexport_file) = export.reexport_file {
            return resolve_repo_export_inner(project, reexport_file, &export.local, visited);
        }
        if let Some(spec) = &export.reexport_specifier {
            return Some(if is_relative_specifier(spec) {
                (
                    ResolvedExportTarget::FileExport(file_id, export.exported.clone()),
                    true,
                )
            } else {
                (
                    ResolvedExportTarget::Package(spec.clone(), export.local.clone()),
                    false,
                )
            });
        }
        return Some(
            resolve_module_callable_inner(project, file_id, &export.local, visited).unwrap_or_else(
                || {
                    (
                        ResolvedExportTarget::FileExport(file_id, export.exported.clone()),
                        false,
                    )
                },
            ),
        );
    }
    if export_name == "default" {
        return None;
    }
    let (mut exact, mut guess, mut guess_ambiguous) = (None, None, false);
    for &star_file in &file.star_reexports {
        let mut branch_visited = visited.clone();
        match resolve_repo_export_inner(project, star_file, export_name, &mut branch_visited) {
            Some((target, false)) if exact.as_ref().is_some_and(|p| p != &target) => return None,
            Some((target, false)) => exact = Some(target),
            Some((target, true)) if guess.as_ref().is_some_and(|p| p != &target) => {
                guess_ambiguous = true;
            }
            Some((target, true)) => guess = Some(target),
            None => {}
        }
    }
    if let Some(target) = exact {
        return Some((target, false));
    }
    if guess_ambiguous {
        return None;
    }
    if let Some(target) = guess {
        return Some((target, true));
    }
    if file.star_packages.is_empty() {
        return None;
    }
    let target = if file.star_reexports.is_empty()
        && file.star_packages.len() == 1
        && !is_relative_specifier(&file.star_packages[0])
    {
        ResolvedExportTarget::Package(file.star_packages[0].clone(), export_name.to_owned())
    } else {
        ResolvedExportTarget::FileExport(file_id, export_name.to_owned())
    };
    Some((target, true))
}

pub(in crate::held_client) fn resolve_module_callable(
    project: &ProjectProjection,
    file_id: FileId,
    local_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<ResolvedExportTarget> {
    resolve_module_callable_inner(project, file_id, local_name, visited).map(|(target, _)| target)
}

fn resolve_module_callable_inner(
    project: &ProjectProjection,
    file_id: FileId,
    local_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<(ResolvedExportTarget, bool)> {
    if !visited.insert((file_id, format!("local:{local_name}"))) {
        return None;
    }
    let file = project.file(file_id);
    if let Some(&callable_id) = file.module_callables.get(local_name) {
        return Some((
            ResolvedExportTarget::Callable(CallableKey {
                file: file_id,
                callable_id,
            }),
            false,
        ));
    }
    if let Some(import) = file.imports.get(local_name) {
        if let Some(next_file) = import.target_file {
            return resolve_repo_export_inner(project, next_file, &import.imported, visited);
        }
        return (!is_relative_specifier(&import.specifier)).then(|| {
            (
                ResolvedExportTarget::Package(import.specifier.clone(), import.imported.clone()),
                false,
            )
        });
    }
    let alias = file
        .local_aliases
        .iter()
        .find(|a| a.scope == 0 && a.name == local_name)?;
    match &alias.target {
        ArgExpr::Callable(id) => Some((
            ResolvedExportTarget::Callable(CallableKey {
                file: file_id,
                callable_id: *id,
            }),
            false,
        )),
        ArgExpr::Local { scope: 0, name } => {
            resolve_module_callable_inner(project, file_id, name, visited)
        }
        _ => None,
    }
}
