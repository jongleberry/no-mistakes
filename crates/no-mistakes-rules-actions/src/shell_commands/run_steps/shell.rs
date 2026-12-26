//! Shell defaults and platform detection for workflow run steps.

use crate::run_scripts::is_bourne_shell;
use crate::yaml_document::Document;

pub(super) fn key_name(document: &Document, key: usize) -> String {
    document
        .scalar_or_primitive(key)
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn default_shell(document: &Document, owner: usize) -> Option<&str> {
    let run = document.field(document.field(owner, "defaults")?, "run")?;
    document.scalar(document.field(run, "shell")?)
}

pub(super) fn posix_template(shell: &str) -> bool {
    is_bourne_shell(shell)
}

pub(super) fn names_windows(document: &Document, id: usize) -> bool {
    if let Some(label) = document.scalar(id) {
        let label = label.to_ascii_lowercase();
        return label == "windows" || label.starts_with("windows-");
    }
    if let Some(labels) = document.field(id, "labels") {
        return names_windows(document, labels);
    }
    document
        .sequence(id)
        .is_some_and(|items| items.iter().any(|&item| names_windows(document, item)))
}
