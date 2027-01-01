use super::{CallSite, CallSitesArgs, CallSitesReport};
use crate::codebase::queries::lang_refs::{CallSiteRows, PreparedLangContext};
use anyhow::Result;

pub(super) fn from_args(args: &CallSitesArgs) -> Result<Option<CallSitesReport>> {
    let Some(rows) = crate::codebase::queries::lang_refs::language_call_rows(
        &args.file,
        &args.export_name,
        args.root.as_deref(),
        None,
    )?
    else {
        return Ok(None);
    };
    Ok(Some(to_report(rows, &args.export_name)))
}

pub fn from_prepared(
    file: &std::path::Path,
    export_name: &str,
    prepared: PreparedLangContext<'_>,
) -> Result<Option<CallSitesReport>> {
    let Some(rows) = crate::codebase::queries::lang_refs::language_call_rows_with_prepared(
        file,
        export_name,
        prepared,
    )?
    else {
        return Ok(None);
    };
    Ok(Some(to_report(rows, export_name)))
}

fn to_report(rows: CallSiteRows, export_name: &str) -> CallSitesReport {
    let call_sites = rows
        .sites
        .into_iter()
        .map(|site| CallSite {
            file: site.file,
            line: site.line,
            caller: None,
            arg_count: 0,
            has_spread: false,
            args: Vec::new(),
            reference_only: true,
            possible: site.possible,
        })
        .collect();
    CallSitesReport {
        file: rows.file,
        selection: rows.selection,
        export: export_name.to_string(),
        call_sites,
        diagnostics: std::sync::Arc::new(rows.diagnostics),
    }
}
