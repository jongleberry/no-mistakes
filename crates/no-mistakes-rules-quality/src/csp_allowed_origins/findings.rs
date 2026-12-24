mod messages;

use super::deferred_urls::append_deferred_url_diagnostics;
use super::finite::{DeferredUrl, FiniteExpr};
use super::{CspDirective, CspFacts, ParsedOrigin, RULE_ID};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) use messages::{
    csp_unanalyzable_finding, origin_finding, parse_error_finding, unanalyzable_finding,
};

pub(crate) struct OriginRef {
    pub(crate) line: usize,
    pub(crate) directive: CspDirective,
    pub(crate) origin: ParsedOrigin,
}

#[derive(Clone, Copy)]
pub(crate) enum UnanalyzableReason {
    DynamicUrl(CspDirective),
    UnparsedUrl(CspDirective),
    DynamicLinkRel,
}

pub(crate) struct UnanalyzableRef {
    pub(crate) line: usize,
    pub(crate) reason: UnanalyzableReason,
}

#[derive(Default)]
pub struct CollectedOrigins {
    pub(crate) refs: Vec<OriginRef>,
    pub(crate) unanalyzable: Vec<UnanalyzableRef>,
    pub(crate) csp_strings: Vec<String>,
    pub(crate) csp_unanalyzable: Vec<usize>,
    /// How many report-only header values the module sets.
    pub(crate) csp_report_only: usize,
    /// Policies whose origin lists or finite constants come from a named import.
    pub(crate) deferred_policies: Vec<DeferredPolicy>,
    /// Bare arrays containing deferred imported values that may be policy arrays.
    pub(crate) deferred_policy_arrays: Vec<DeferredPolicyArray>,
    /// URLs whose origin expressions depend on a named import.
    pub(crate) deferred_urls: Vec<DeferredUrl>,
    /// Sound `export const` string arrays in this module, keyed by export name.
    pub(crate) const_string_exports: BTreeMap<String, Vec<String>>,
    /// Sound `export const` finite string values in this module, keyed by export name.
    pub(crate) const_finite_string_exports: BTreeMap<String, Vec<String>>,
}

pub(crate) struct DeferredPolicy {
    pub(crate) line: usize,
    pub(crate) parts: Vec<DeferredPart>,
    pub(crate) require_policy: bool,
}

pub(crate) struct DeferredPolicyArray {
    pub(crate) line: usize,
    pub(crate) deferred_elements: Vec<Vec<DeferredPart>>,
    pub(crate) has_unknown: bool,
}

#[derive(Clone)]
pub(crate) enum DeferredPart {
    Text(String),
    Finite {
        expr: FiniteExpr,
        nonce_slot: bool,
    },
    Origins {
        module: PathBuf,
        export_name: String,
        separator: String,
    },
}

static EMPTY_ORIGINS: std::sync::LazyLock<CollectedOrigins> =
    std::sync::LazyLock::new(CollectedOrigins::default);

pub fn origins_from_payload(
    payload: Option<&(dyn std::any::Any + Send + Sync)>,
) -> &CollectedOrigins {
    payload.map_or(&*EMPTY_ORIGINS, |payload| {
        payload
            .downcast_ref::<CollectedOrigins>()
            .expect("csp-allowed-origins file fact payload")
    })
}

pub(super) fn append_origin_diagnostics(
    diagnostics: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
    file: &str,
    origins: &CollectedOrigins,
    loaded: &super::load::LoadedPolicy,
    app: &super::Application<'_>,
    facts: &impl CspFacts,
    csp_label: &str,
) {
    if !loaded.policy.is_empty() && loaded.unanalyzable.is_empty() {
        for origin_ref in &origins.refs {
            if !loaded
                .policy
                .allows(origin_ref.directive, &origin_ref.origin, &app.self_origins)
            {
                diagnostics.findings.push(origin_finding(
                    file,
                    origin_ref.line,
                    origin_ref.directive,
                    &origin_ref.origin,
                    csp_label,
                    app.message,
                ));
            }
        }
    }
    append_deferred_url_diagnostics(
        diagnostics,
        file,
        &origins.deferred_urls,
        loaded,
        app,
        facts,
        csp_label,
    );
    for item in &origins.unanalyzable {
        diagnostics.unanalyzable(
            app.unanalyzable,
            unanalyzable_finding(file, item, csp_label, app.message),
        );
    }
}
