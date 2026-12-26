use super::{
    filter_findings, make_finding, parse_rust_file_facts, AllowKind, Options, RuleFinding,
    RustFileFacts, RustModuleFactsLoader, RustModuleRootKind,
};
use no_mistakes_testing_engine::test_no_skips::{self as engine, RustSkipDetail};
use std::path::Path;

pub(super) fn scan(
    display: &str,
    path: &Path,
    source: &str,
) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
    let facts =
        parse_rust_file_facts(source).map_err(|err| format!("failed to parse Rust file: {err}"))?;
    let kind = RustModuleRootKind::Standalone;
    let mut gap = None;
    let findings = scan_facts(display, path, &facts, kind, &mut |_| None, &mut gap);
    gap.map_or(Ok(findings), Err)
}

pub(super) fn scan_facts(
    display: &str,
    path: &Path,
    facts: &RustFileFacts,
    root_kind: RustModuleRootKind,
    load_facts: RustModuleFactsLoader<'_>,
    gap: &mut Option<String>,
) -> Vec<(AllowKind, RuleFinding)> {
    let mut out = Vec::new();
    engine::visit_skips(
        path,
        facts,
        root_kind,
        load_facts,
        gap,
        |name, line, detail| {
            out.push(skip_finding(display, name, line, detail));
        },
    );
    out
}

#[derive(Default)]
pub struct RustModuleContexts(engine::RustModuleContexts);

impl RustModuleContexts {
    pub fn add_target(
        &mut self,
        path: &Path,
        facts: &RustFileFacts,
        load: RustModuleFactsLoader<'_>,
        failures: &mut Vec<String>,
    ) {
        self.0.add_target(path, facts, load, failures);
    }

    pub fn add_unmounted(
        &mut self,
        path: &Path,
        facts: &RustFileFacts,
        kind: RustModuleRootKind,
        reason: String,
        load: RustModuleFactsLoader<'_>,
    ) {
        self.0.add_unmounted(path, facts, kind, reason, load);
    }

    pub fn scan(
        &self,
        display: &str,
        path: &Path,
        facts: &RustFileFacts,
        options: &Options,
        gap: &mut Option<String>,
    ) -> Option<Vec<RuleFinding>> {
        let mut raw = Vec::new();
        self.0.visit_skips(path, facts, gap, |name, line, detail| {
            raw.push(skip_finding(display, name, line, detail));
        })?;
        Some(filter_findings(raw, options))
    }
}

fn skip_finding(
    display: &str,
    name: &str,
    line: usize,
    detail: RustSkipDetail,
) -> (AllowKind, RuleFinding) {
    let (kind, message) = match detail {
        RustSkipDetail::Ignore => (AllowKind::Ignore, format!(
            "Rust test `{name}` is marked `#[ignore]`; fix or remove the skip so CI runs it."
        )),
        RustSkipDetail::CfgAlwaysFalse => (AllowKind::Conditional, format!(
            "Rust test `{name}` is disabled with `#[cfg(any())]`; fix or remove the conditional skip."
        )),
        RustSkipDetail::CfgAttrIgnore => (AllowKind::Conditional, format!(
            "Rust test `{name}` is conditionally ignored with `#[cfg_attr(..., ignore)]`; fix or remove the conditional skip."
        )),
    };
    make_finding(display, line, kind, message)
}
