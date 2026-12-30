use super::exports::{export_name, star_source, Binding, Modules};
use super::{AnalysisDiagnostics, Reporter};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::codebase::ts_symbols::{ExportKind, FileSymbols};
use no_mistakes_core::fx::{fx_set, FxHashSet};
use std::collections::BTreeSet;
use std::path::Path;

pub const RULE_ID: &str = "no-placeholder-never-type-reexports";

pub(super) fn check(
    modules: &Modules<'_>,
    reporter: &Reporter<'_>,
    output: &mut AnalysisDiagnostics,
    symbols: &FileSymbols,
) {
    for export in &symbols.exports {
        if export.separate_from_type_import(symbols) {
            continue;
        }
        if let Some(source) = star_source(export) {
            if export.is_type_only {
                check_star(modules, reporter, output, export.line, source);
            }
            continue;
        }
        let local = export.local.as_deref().unwrap_or(&export.name);
        let import = symbols.imports.iter().find(|import| import.local == local);
        let sourced = matches!(export.kind, ExportKind::ReExport { .. });
        if !sourced && import.is_none() {
            continue;
        }
        let name = export_name(export);
        let is_type = export.is_type_only || import.is_some_and(|import| import.is_type_only);
        match modules.named(reporter.path, name, true) {
            Binding::Unknown | Binding::Missing if is_type => {
                unknown(reporter, output, export.line, name);
            }
            binding => report_never(modules, reporter, output, export.line, name, binding),
        }
    }
}

fn check_star<'a>(
    modules: &Modules<'a>,
    reporter: &Reporter<'a>,
    output: &mut AnalysisDiagnostics,
    line: u32,
    source: &str,
) {
    let target = match modules.target(reporter.path, source, ImportKind::Type) {
        Some(ImportTarget::File(target)) => target,
        Some(ImportTarget::External) => return,
        _ => {
            unknown(reporter, output, line, source);
            return;
        }
    };
    let mut names = BTreeSet::new();
    let mut complete = collect_star_names(modules, target, &mut fx_set(), &mut names);
    let shadowed: FxHashSet<_> = modules
        .types(reporter.path)
        .into_iter()
        .flat_map(|(symbols, _)| &symbols.exports)
        .filter(|export| star_source(export).is_none())
        .map(export_name)
        .collect();
    for name in names.into_iter().filter(|name| !shadowed.contains(name)) {
        let origin = modules.named(target, name, true);
        let exported = modules.named(reporter.path, name, true);
        complete &= !matches!(origin, Binding::Unknown | Binding::Missing)
            && !matches!(exported, Binding::Unknown | Binding::Missing);
        if origin == exported {
            report_never(modules, reporter, output, line, name, origin);
        }
    }
    if !complete {
        unknown(reporter, output, line, source);
    }
}

fn collect_star_names<'a>(
    modules: &Modules<'a>,
    file: &'a Path,
    seen: &mut FxHashSet<&'a Path>,
    names: &mut BTreeSet<&'a str>,
) -> bool {
    if !seen.insert(file) {
        return true;
    }
    let Some((symbols, _)) = modules.types(file) else {
        return false;
    };
    let mut complete = true;
    for export in &symbols.exports {
        if let Some(source) = star_source(export) {
            complete &= match modules.target(
                file,
                source,
                if export.is_type_only {
                    ImportKind::Type
                } else {
                    ImportKind::Static
                },
            ) {
                Some(ImportTarget::File(target)) => {
                    collect_star_names(modules, target, seen, names)
                }
                Some(ImportTarget::External) => true,
                _ => false,
            };
        } else if export_name(export) != "default" {
            names.insert(export_name(export));
        }
    }
    complete
}

fn report_never(
    modules: &Modules<'_>,
    reporter: &Reporter<'_>,
    output: &mut AnalysisDiagnostics,
    line: u32,
    name: &str,
    binding: Binding<'_>,
) {
    let Binding::Local(file, local) = binding else {
        return;
    };
    if file != reporter.path
        && modules
            .types(file)
            .is_some_and(|(_, aliases)| aliases.contains(local))
    {
        let origin = relative_slash_path(reporter.root, file);
        reporter.emit(output, line, Some(name), format!(
            "Type re-export `{name}` exposes the `never` placeholder `{local}` in {origin}. Define the real type or remove the re-export."
        ));
    }
}

fn unknown(reporter: &Reporter<'_>, output: &mut AnalysisDiagnostics, line: u32, name: &str) {
    reporter.emit(output, line, None, format!(
        "Cannot resolve type re-export `{name}`. Point the export at a visible module with an explicit type declaration."
    ));
}
