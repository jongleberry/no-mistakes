use super::{document::Documents, DeclaredPayloadSchema};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Component, Path};
use std::sync::Arc;

/// A readable document whose pointer selects a value.
pub(super) struct Selected {
    document: Arc<Value>,
    pointer: String,
}

impl Selected {
    pub(super) fn get(&self) -> &Value {
        // `load` proved the pointer resolves in this immutable document.
        self.document.pointer(&self.pointer).unwrap_or(&Value::Null)
    }
}

pub(super) fn load(
    root: &Path,
    reference: &DeclaredPayloadSchema,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
    documents: &Documents,
) -> Result<Selected, String> {
    let document = read_document(root, reference, allowed, sources, documents)?;
    selected(&document, reference)?;
    Ok(Selected {
        document,
        pointer: reference.pointer.clone(),
    })
}

/// Validate document identity and integrity before anything may skip schema proof.
fn read_document(
    root: &Path,
    reference: &DeclaredPayloadSchema,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
    documents: &Documents,
) -> Result<Arc<Value>, String> {
    let path = Path::new(&reference.file);
    if reference.file.is_empty()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(
            "file must be a nonempty root-relative path without `.` or `..` components".into(),
        );
    }
    if !allowed.contains(&reference.file) {
        return Err(
            "schema document is missing, ignored, or outside the configured rule scope".into(),
        );
    }
    validate_pointer(&reference.pointer)?;
    let document = documents.get(sources, &no_mistakes_core::config::resolve(root, path))?;
    Ok(document)
}

fn selected<'a>(
    document: &'a Value,
    reference: &DeclaredPayloadSchema,
) -> Result<&'a Value, String> {
    document
        .pointer(&reference.pointer)
        .ok_or_else(|| "JSON pointer does not select a schema".to_string())
}

fn validate_pointer(pointer: &str) -> Result<(), String> {
    if !pointer.is_empty() && !pointer.starts_with('/') {
        return Err("pointer must be empty or an RFC 6901 JSON pointer beginning with `/`".into());
    }
    let mut chars = pointer.chars();
    while let Some(c) = chars.next() {
        if c == '~' && !matches!(chars.next(), Some('0' | '1')) {
            return Err("pointer escape must be `~0` or `~1`".into());
        }
    }
    Ok(())
}

pub(super) fn finding_line(
    root: &Path,
    file: &str,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
) -> usize {
    // Anchor at the document opening, not a fabricated pointer-specific span.
    // Leading line directives can then suppress unavailable declarations too.
    if allowed.contains(file) {
        if let Some(source) = reread_source(
            sources,
            &no_mistakes_core::config::resolve(root, Path::new(file)),
        ) {
            return source
                .lines()
                .position(|line| {
                    let line = line.trim();
                    !line.is_empty() && !line.starts_with("//")
                })
                .map_or(1, |index| index + 1);
        }
    }
    1
}
