use super::shared::{rel_str, Target};
use crate::codebase::dependencies::graph::SymbolIndex;
use crate::codebase::syntax_errors::from_root as syntax_error_from_root;
use crate::codebase::ts_symbols::{extract_symbols_from_program, Export, ExportKind, FileSymbols};
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;

mod build;
mod importers;
pub(crate) use build::{
    build_reverse_analysis, collect_prepared_reverse_facts, collect_reverse_facts,
    collect_target_import_facts, complete_reverse_facts, expand_reverse_components,
    finish_reverse_analysis,
};

pub(crate) fn record_missing_resource_gaps(
    files: &crate::codebase::dependencies::graph::GraphFiles,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    target: &Target,
    catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    diagnostics: &mut super::diagnostics::QueryDiagnostics,
) {
    use crate::codebase::dependencies::graph;
    let resolver = graph::GraphImportResolver::new(
        catalog.config_for(&target.abs_file),
        Some(catalog),
        files,
        None,
        None,
        &target.session,
    );
    for (path, file_facts) in facts.iter() {
        if file_facts.component_resource_gap.is_some() {
            continue;
        }
        if let Some(message) =
            graph::missing_component_resource(&target.root, path, file_facts, files, &resolver)
        {
            diagnostics.record_gap(
                path,
                &target.root,
                super::diagnostics::Reason::ComponentResourceGap,
                message,
            );
        }
    }
}
pub(crate) use importers::{direct_importer_paths, export_importer_paths};

pub(crate) struct ReverseAnalysis {
    pub(crate) index: SymbolIndex,
    pub(super) catalog: Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(super) facts: crate::codebase::ts_source::facts::TsFactMap,
    pub(crate) diagnostics: super::diagnostics::QueryDiagnostics,
}

impl ReverseAnalysis {
    pub(crate) fn from_prepared(
        index: SymbolIndex,
        prepared: &super::shared::ReversePrepared,
        facts: crate::codebase::ts_source::facts::TsFactMap,
        root: &Path,
    ) -> Self {
        let files = prepared.graph_files.import_sources(Some(&facts));
        let diagnostics =
            super::diagnostics::QueryDiagnostics::from_prepared(files.as_ref(), &facts, root);
        Self {
            index,
            catalog: Arc::clone(&prepared.tsconfig_catalog),
            facts,
            diagnostics,
        }
    }

    pub(crate) fn symbols(&self, target: &Target) -> Result<FileSymbols> {
        symbols_from_prepared(target, &self.facts)
    }
}

pub(crate) fn symbols_from_prepared(
    target: &Target,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
) -> Result<FileSymbols> {
    // The canonical parser-cache predicate covers all source-type
    // distinctions, including `.mts`, `.cts`, and declaration files.
    // Reuse prepared facts only where their native parse mode is exactly
    // the historical `extract_symbols_at_path` mode.
    if crate::ast::legacy_symbols_share_standard_parse(&target.abs_file) {
        return symbols_from_facts(target, facts);
    }
    let source = target
        .sources
        .read_source_path(&target.abs_file)
        .context(format!("reading {}", target.abs_file.display()))?;
    // Reverse facts use each file's native source type for the project-
    // wide index. The queried file instead preserves the historical
    // `extract_symbols_at_path` source type for this non-equivalent path.
    target
        .session
        .with_legacy_symbols_program(&target.abs_file, &source, |program, source, _| {
            extract_symbols_from_program(program, source)
        })
        .map_err(|error| syntax_error_from_root(&target.root, error))
}

fn symbols_from_facts(
    target: &Target,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
) -> Result<FileSymbols> {
    let Some(facts) = facts.get(&target.abs_file) else {
        anyhow::bail!("missing facts for {}", target.abs_file.display());
    };
    if facts.fatal_parse_error {
        if let Some(error) = &facts.parse_error {
            anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
                rel_str(&target.abs_file, &target.root),
                error
            ));
        }
        anyhow::bail!(
            "fatal parser failure while extracting symbols from {}",
            target.abs_file.display()
        );
    }
    // Recovered parser facts can retain top-level symbols alongside a
    // diagnostic. Direct symbol extraction does the same unless the
    // parser panicked, which is tracked separately above.
    if let Some(symbols) = facts.symbols.clone() {
        return Ok(Arc::unwrap_or_clone(symbols));
    }
    if let Some(error) = &facts.parse_error {
        anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
            rel_str(&target.abs_file, &target.root),
            error
        ));
    }
    anyhow::bail!("missing symbols for {}", target.abs_file.display());
}
/// Find an export by its public name, also accepting `default` for the default
/// export (whose stored name is the local declaration name).
pub(crate) fn find_export_index(symbols: &FileSymbols, name: &str) -> Option<usize> {
    symbols
        .exports
        .iter()
        .position(|export| export.name == name)
        .or_else(|| {
            (name == "default")
                .then(|| {
                    symbols
                        .exports
                        .iter()
                        .position(|export| export.kind == ExportKind::Default)
                })
                .flatten()
        })
}

pub(crate) fn find_export<'a>(symbols: &'a FileSymbols, name: &str) -> Option<&'a Export> {
    find_export_index(symbols, name).map(|index| &symbols.exports[index])
}

pub(crate) fn export_kind_str(kind: &ExportKind) -> &'static str {
    match kind {
        ExportKind::Function => "function",
        ExportKind::Class => "class",
        ExportKind::Const => "const",
        ExportKind::Let => "let",
        ExportKind::Var => "var",
        ExportKind::TypeAlias => "type",
        ExportKind::Interface => "interface",
        ExportKind::Enum => "enum",
        ExportKind::Default => "default",
        ExportKind::ReExport { .. } => "re-export",
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
