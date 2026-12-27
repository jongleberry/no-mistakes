use super::render::{render, resolve_format, to_json};
use super::reverse::{build_reverse_analysis, export_importer_paths, export_kind_str};
use super::shared::{read_symbols, rel_str, resolve_target_with_config};
use crate::cli::Format;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::syntax_errors::from_root as syntax_error_from_root;
use crate::codebase::ts_resolver::{
    ImportResolver, ImportResolverFacade, WorkspaceFallbackResolver,
};
use crate::codebase::ts_symbols::ExportKind;
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::{io, path::PathBuf, process::ExitCode};

mod render;

/// `exports-of`: list a file's named exports and who imports each.
#[derive(clap::Parser, Debug)]
pub struct ExportsOfArgs {
    /// The TS/JS file to inspect (relative to --root or absolute).
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Path to tsconfig.json for resolving import specifiers.
    #[arg(long, value_name = "FILE")]
    pub tsconfig: Option<PathBuf>,

    /// Skip the reverse import scan and only list exports (instant, no importers).
    #[arg(long, default_value_t = false)]
    pub no_importers: bool,

    /// Output format: json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Serialize)]
struct ExportRow {
    name: String,
    kind: &'static str,
    line: u32,
    /// Resolved re-export target, root-relative. Only set for re-exports.
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved: Option<String>,
    importers: Vec<String>,
}

#[derive(Serialize)]
pub struct ExportsOfReport {
    file: String,
    exports: Vec<ExportRow>,
    #[serde(flatten)]
    diagnostics: Option<super::diagnostics::QueryDiagnostics>,
}

fn compute_with_config(
    args: &ExportsOfArgs,
    config: Option<&std::path::Path>,
) -> Result<ExportsOfReport> {
    if let Some(language) = super::lang_refs::language_label(&args.file) {
        anyhow::bail!("exports-of supports JavaScript and TypeScript only. Use symbols for {language} declarations.");
    }
    anyhow::ensure!(
        oxc_span::SourceType::from_path(&args.file).is_ok(),
        "exports-of supports JavaScript and TypeScript only."
    );
    let target = resolve_target_with_config(
        &args.file,
        args.root.as_deref(),
        args.tsconfig.as_deref(),
        config,
    )?;
    let (symbols, analysis) = if args.no_importers {
        let symbols = read_symbols(&target.abs_file, &target.sources)
            .map_err(|error| syntax_error_from_root(&target.root, error))?;
        (symbols, None)
    } else {
        let analysis = build_reverse_analysis(&target)?;
        (analysis.symbols(&target)?, Some(analysis))
    };
    // Explicit configuration is authoritative even when the target has no
    // re-exports. Automatic configuration remains lazy for ordinary exports.
    target.validate_explicit_tsconfig()?;
    // Target re-export rendering retains the single-file command's nearest
    // visible-tsconfig semantics and falls back to workspace package exports /
    // `#imports`. Ordinary exports do not need a resolver or workspace map.
    let has_reexport = symbols
        .exports
        .iter()
        .any(|export| matches!(export.kind, ExportKind::ReExport { .. }));
    let base_resolver = has_reexport
        .then(|| {
            target.config_with_emit().map(|(config, emit, conditions)| {
                let base = ImportResolver::new_with_mode(config, emit.resolution_mode())
                    .with_custom_conditions(conditions)
                    .with_visible(target.visible_files())
                    .with_sources(std::sync::Arc::clone(&target.sources)
                        as std::sync::Arc<
                            dyn no_mistakes_ts_analysis::source_access::SourceAccess,
                        >);
                (base, emit.node_module_mode())
            })
        })
        .transpose()?;
    let workspace = has_reexport.then(|| target.workspace());
    let resolver =
        base_resolver
            .as_ref()
            .zip(workspace.as_deref())
            .map(|((base, node_mode), workspace)| {
                let resolver =
                    WorkspaceFallbackResolver::new(base, workspace, target.visible_files());
                let static_kind = if *node_mode {
                    crate::codebase::ts_resolver::node_static_import_kind(
                        workspace,
                        &target.abs_file,
                    )
                } else {
                    ImportKind::Static
                };
                (resolver, static_kind)
            });

    let exports = symbols
        .exports
        .iter()
        .map(|export| {
            let target_path = if let ExportKind::ReExport { source, .. } = &export.kind {
                let (resolver, static_kind) =
                    resolver.as_ref().expect("re-export resolver is prepared");
                let load = match export.import_kind() {
                    ImportKind::Static => *static_kind,
                    kind => kind,
                };
                resolver
                    .resolve_for_load(source, &target.abs_file, load)
                    .map(|abs| rel_str(&abs, &target.root))
            } else {
                None
            };
            let importers = analysis
                .as_ref()
                .map(|analysis| {
                    export_importer_paths(&analysis.index, &target.abs_file, export, &target.root)
                })
                .unwrap_or_default();
            ExportRow {
                name: export.name.clone(),
                kind: export_kind_str(&export.kind),
                line: export.line,
                resolved: target_path,
                importers,
            }
        })
        .collect();

    let diagnostics = analysis.map(|mut analysis| {
        if symbols.incomplete_cjs_exports {
            analysis
                .diagnostics
                .record_incomplete_cjs_exports(&target.abs_file, &target.root);
        }
        analysis.diagnostics
    });
    Ok(ExportsOfReport {
        file: rel_str(&target.abs_file, &target.root),
        exports,
        diagnostics,
    })
}

pub fn run(args: ExportsOfArgs) -> Result<ExitCode> {
    let report = compute_with_config(&args, None)?;
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let mut out = io::stdout().lock();
    render(&report, format, &mut out)?;
    Ok(ExitCode::SUCCESS)
}
pub fn run_json(args: ExportsOfArgs) -> Result<String> {
    run_json_with_config(args, None)
}
pub fn run_json_with_config(
    args: ExportsOfArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    to_json(&compute_with_config(&args, config)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
