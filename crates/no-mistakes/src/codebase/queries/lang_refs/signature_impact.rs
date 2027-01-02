use super::load::{self, PreparedLangContext};
use super::unread_uses::UnreadUses;
use super::view::View;
use crate::cli::Format;
use crate::codebase::symbols::{
    write_signature_impact_report, CallerEntry, ImpactWarning, SignatureImpactReport,
    SymbolLocation, SymbolsArgs,
};
use anyhow::{bail, Result};
use std::io::Write;
use std::path::Path;

use super::receivers;
mod suggested;

pub(super) fn write_signature_impact(
    args: &SymbolsArgs,
    prepared: Option<PreparedLangContext<'_>>,
    format: Format,
    w: &mut dyn Write,
) -> Result<()> {
    let report = collect_signature_impact(args, prepared)?;
    write_signature_impact_report(&report, format, w)
}

fn collect_signature_impact(
    args: &SymbolsArgs,
    prepared: Option<PreparedLangContext<'_>>,
) -> Result<SignatureImpactReport> {
    if args.files.len() != 1 {
        bail!("signature-impact mode requires exactly one file");
    }
    let Some(symbol) = args.symbol.as_deref().filter(|value| !value.is_empty()) else {
        bail!("signature-impact mode requires --symbol <SYMBOL>");
    };
    let file = &args.files[0];
    let Some(kind) = load::frontend(file) else {
        bail!("pass only language files, or only TypeScript files, to symbols");
    };
    if !kind.supports_signature_impact() {
        bail!(
            "signature-impact supports TypeScript, Rust, Swift, and .NET; {} files have name references only",
            kind.label()
        );
    }
    let view = super::reference_view_with_options(
        file,
        args.root.as_deref(),
        args.config.as_deref(),
        prepared,
        true,
    )?
    .expect("checked language above");
    if let Some(first) = view.unread_files().first() {
        bail!(
            "signature-impact could not analyze `{}`: could not read source file",
            load::rel(first, &view.root)
        );
    }
    if let Some((first, gap)) = view.build_target_gaps().first() {
        bail!(
            "signature-impact could not analyze `{}`: {}",
            load::rel(first, &view.root),
            gap.signature_impact_reason()
        );
    }
    build_report(file, symbol, &view)
}

fn build_report(file: &Path, symbol: &str, view: &View) -> Result<SignatureImpactReport> {
    let mut selection = super::rust_selection::Selection::resolve(view, symbol);
    let Some((line, kind)) = view
        .declaration_info_in(&view.abs_file, symbol)
        .or_else(|| selection.candidates.first().map(|c| (c.line, c.kind)))
    else {
        bail!("`{symbol}` is not exported by `{}`", file.display());
    };
    let definition = SymbolLocation {
        file: view.rel_file.clone(),
        symbol: symbol.to_string(),
        line,
        kind,
    };
    let via = vec![view.frontend().ref_edge_label()];
    let mut exports = vec![definition.clone()];
    let mut unread = UnreadUses::new(view);
    let (mut caller_depths, aliases) =
        super::walk::references(view, symbol, &mut selection, &mut unread, |_, _, _, _| {});
    let mut possible = std::collections::BTreeSet::new();
    let mut warnings = Vec::new();
    receivers::swift_callers(
        view,
        symbol,
        &definition,
        &mut caller_depths,
        &mut possible,
        &mut warnings,
    );
    if let super::view::Facts::Dotnet(facts) = &view.facts {
        let (proven, inferred) = receivers::split_candidates(view, symbol);
        for path in proven {
            caller_depths.entry(path).or_insert(1);
        }
        for path in inferred {
            if let std::collections::btree_map::Entry::Vacant(entry) = caller_depths.entry(path) {
                possible.insert(entry.key().clone());
                entry.insert(1);
            }
        }
        if !possible.is_empty() {
            warnings.push(ImpactWarning {
                r#type: "inferred-receiver",
                message: "Possible callers use a partial field, a factory result or different types across initializer branches. Shadowing, overloads and conversions can change the binding.".into(),
            });
        }
        for path in crate::codebase::dotnet::csharp_invocations::extension_callers(
            facts,
            &view.abs_file,
            symbol,
        ) {
            if let std::collections::btree_map::Entry::Vacant(entry) = caller_depths.entry(path) {
                possible.insert(entry.key().clone());
                entry.insert(1);
            }
        }
    }
    exports.extend(aliases);
    exports.sort();
    exports.dedup();

    let mut production_callers = Vec::new();
    let mut test_callers = Vec::new();
    for (path, depth) in &caller_depths {
        let entry = CallerEntry {
            possible: possible.contains(path),
            file: load::rel(path, &view.root),
            symbol: None,
            depth: *depth,
            via: via.clone(),
        };
        if view.is_test_file(path, false) {
            test_callers.push(entry);
        } else {
            production_callers.push(entry);
        }
    }
    sort_callers(&mut production_callers);
    sort_callers(&mut test_callers);

    let suggested_tests =
        suggested::collect_suggested_tests(view, &caller_depths, &via, &mut unread);
    if suggested_tests.is_empty() {
        warnings.push(ImpactWarning {
            r#type: "no-suggested-tests",
            message: "No test files were reachable from this symbol.".to_string(),
        });
    }
    warnings.extend(unread.iter().map(|(file, message)| ImpactWarning {
        r#type: "unread-include",
        message: format!(
            "Callers and tests can be missing. {}: {message}",
            load::rel(file, &view.root)
        ),
    }));

    if selection.ambiguous {
        warnings.push(ImpactWarning {
            r#type: "ambiguous-symbol",
            message:
                "Multiple Rust declarations match. See candidates for each item and its references."
                    .into(),
        });
    }
    Ok(SignatureImpactReport {
        selection,
        roots: vec![format!("{}#{symbol}", file.display())],
        symbol: symbol.to_string(),
        definition,
        exports,
        production_callers,
        affected_imports: Default::default(),
        test_callers,
        suggested_tests,
        warnings,
        unanalyzed: Vec::new(),
    })
}

fn sort_callers(callers: &mut [CallerEntry]) {
    callers.sort_by(|a, b| (a.depth, a.file.as_str()).cmp(&(b.depth, b.file.as_str())));
}
