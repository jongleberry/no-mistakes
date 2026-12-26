use super::Warning;

/// Warnings that explain why a selection is wider than the known links, or
/// can miss a test through an unresolved import.
const KINDS: [&str; 6] = [
    "dotnet-msbuild-fallback",
    "python-import-unresolved",
    "unreadable-launch-folder",
    "unplaced-rust-name",
    super::queue_globs::WARNING_TYPE,
    super::unread_markdown::WARNING_TYPE,
];

/// For the formats that have no field for warnings.
pub(crate) fn print(warnings: &[Warning]) {
    for warning in warnings {
        if KINDS.contains(&warning.r#type.as_str()) {
            eprintln!("warning: {}: {}", warning.file, warning.message);
        }
    }
}
