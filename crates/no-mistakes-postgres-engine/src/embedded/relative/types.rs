use super::super::EmbeddedSqlCall;

/// A relative import of a configured factory or type, unresolved during the fact parse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RelativeScopedCandidate {
    pub specifier: String,
    pub imported_name: String,
    pub local_name: String,
    pub factory: bool,
    pub type_import: bool,
}

/// Source span that would bind `name` if one of `owners` resolves into the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRelativeSpan {
    pub owners: Vec<u32>,
    pub name: String,
    pub start: u32,
    pub end: u32,
}

/// Executor call recorded in source order, applied only if an owner is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRelativeCall {
    pub seq: u32,
    pub owners: Vec<u32>,
    pub call: EmbeddedSqlCall,
}

/// Relative scoped imports from one file, cleared once projected.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PendingRelativeScope {
    pub typed: crate::embedded::receiver_types::Pending,
    pub candidates: Vec<RelativeScopedCandidate>,
    pub spans: Vec<PendingRelativeSpan>,
    pub calls: Vec<PendingRelativeCall>,
    /// SQL-looking member queries keyed by provisional call sequence.
    pub diagnostic_member_queries:
        std::collections::BTreeMap<u32, crate::embedded::UnprovenMemberQuery>,
    /// Sequence numbers parallel to confirmed `calls`, set only when provisional spans exist.
    pub confirmed_order: Vec<u32>,
    pub call_spans: std::collections::BTreeMap<u32, (u32, u32)>,
    /// Imported names whose members may close this file's identifiers.
    pub imports: Option<Box<ImportDemand>>,
    /// This file's facts if its exported literal lists are never written.
    pub export_trust: Option<Box<ExportTrust>>,
}

impl PendingRelativeScope {
    pub fn needs_projection(&self) -> bool {
        !self.candidates.is_empty()
            || !self.typed.requests.is_empty()
            || !self.typed.named_calls.is_empty()
    }
}

/// An alternative projection, applied only after every importer is read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportTrust {
    pub names: Vec<String>,
    pub facts: crate::embedded::EmbeddedSqlFileFacts,
}

/// The imports that can supply members to deferred SQL templates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDemand {
    pub requests: Vec<crate::embedded::walk::ImportRequest>,
}
