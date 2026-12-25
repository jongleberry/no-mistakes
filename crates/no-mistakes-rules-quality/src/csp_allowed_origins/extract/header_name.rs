//! The two headers that carry a policy.

/// Whether browsers enforce what a header carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::csp_allowed_origins) enum HeaderKind {
    Enforced,
    ReportOnly,
}

impl HeaderKind {
    /// The kind of a header that has one of `names`, or `None` for another
    /// header. A policy that can be enforced is judged as enforced, like every
    /// other policy with alternatives.
    pub(in crate::csp_allowed_origins) fn of(names: &[String]) -> Option<Self> {
        if names.iter().any(|name| is_csp_header_name(name)) {
            Some(Self::Enforced)
        } else if names.iter().any(|name| is_report_only_header_name(name)) {
            Some(Self::ReportOnly)
        } else {
            None
        }
    }
}

pub(super) fn is_csp_header_name(raw: &str) -> bool {
    raw.trim().eq_ignore_ascii_case("content-security-policy")
}

pub(super) fn is_report_only_header_name(raw: &str) -> bool {
    raw.trim()
        .eq_ignore_ascii_case("content-security-policy-report-only")
}
