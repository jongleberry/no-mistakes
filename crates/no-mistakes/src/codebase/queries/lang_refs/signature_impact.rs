use super::kind::Frontend;
use super::load::{self, Corpus, PreparedLangContext};
use super::unread_uses::UnreadUses;
use super::view::View;
use crate::cli::Format;
use crate::codebase::symbols::{
    write_signature_impact_report, CallerEntry, ImpactWarning, SignatureImpactReport,
    SymbolLocation, SymbolsArgs,
};
use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};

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
    let view = match prepared {
        Some(ctx) => {
            let corpus = Corpus::from_prepared(ctx);
            let abs =
                crate::codebase::queries::shared::resolve_input_file_checked(file, &corpus.root)?;
            load::prepare_file_in_corpus(&corpus, &abs, kind)?
        }
        None => load::prepare_file(file, args.root.as_deref(), args.config.as_deref())?
            .ok_or_else(|| {
                anyhow::anyhow!("pass only language files, or only TypeScript files, to symbols")
            })?,
    };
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
    let Some((line, kind)) = view.declaration_info_in(&view.abs_file, symbol) else {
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
    let mut caller_depths: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let mut queue = VecDeque::from([(view.abs_file.clone(), symbol.to_string(), 0usize)]);
    let mut visited = BTreeSet::from([(view.abs_file.clone(), symbol.to_string())]);
    let mut unread = UnreadUses::new(view);
    while let Some((current_file, current_name, depth)) = queue.pop_front() {
        let refs = if depth == 0 {
            view.reference_files(&current_name)
        } else {
            view.reference_files_from(&current_file, &current_name)
        };
        unread.add(&current_file, &current_name, &refs);
        for path in refs
            .into_iter()
            .filter(|p| p != &view.abs_file)
            .chain(std::iter::once(current_file.clone()))
        {
            if path != current_file {
                caller_depths
                    .entry(path.clone())
                    .and_modify(|prev| *prev = (*prev).min(depth + 1))
                    .or_insert(depth + 1);
            }
            if view.frontend() != Frontend::Rust {
                continue;
            }
            let aliases = super::view_meta::rust_re_exports_of(
                &view.facts,
                &path,
                &current_file,
                &current_name,
            );
            for (alias, re_line) in aliases {
                exports.push(SymbolLocation {
                    file: load::rel(&path, &view.root),
                    symbol: alias.clone(),
                    line: re_line,
                    kind: "re-export",
                });
                if visited.insert((path.clone(), alias.clone())) {
                    queue.push_back((path.clone(), alias, depth + 1));
                }
            }
        }
    }
    exports.sort();
    exports.dedup();

    let mut production_callers = Vec::new();
    let mut test_callers = Vec::new();
    for (path, depth) in &caller_depths {
        let entry = CallerEntry {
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
    let mut warnings = Vec::new();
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

    Ok(SignatureImpactReport {
        roots: vec![format!("{}#{symbol}", file.display())],
        symbol: symbol.to_string(),
        definition,
        exports,
        production_callers,
        test_callers,
        suggested_tests,
        warnings,
        unanalyzed: Vec::new(),
    })
}

fn sort_callers(callers: &mut [CallerEntry]) {
    callers.sort_by(|a, b| (a.depth, a.file.as_str()).cmp(&(b.depth, b.file.as_str())));
}
