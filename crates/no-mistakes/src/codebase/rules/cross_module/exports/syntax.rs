use super::{Export, ExportKind};

pub(in crate::codebase::rules::cross_module) fn export_name(export: &Export) -> &str {
    if matches!(export.kind, ExportKind::Default) {
        "default"
    } else {
        &export.name
    }
}

pub(in crate::codebase::rules::cross_module) fn star_source(export: &Export) -> Option<&str> {
    match &export.kind {
        ExportKind::ReExport { source, imported } if imported == "*" && export.name == "*" => {
            Some(source)
        }
        _ => None,
    }
}
