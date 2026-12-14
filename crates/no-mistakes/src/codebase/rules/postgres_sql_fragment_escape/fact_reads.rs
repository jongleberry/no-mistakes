pub(super) use super::load_windows::window_loads_module;
use super::load_windows::{depth_zero_callee, depth_zero_callee_with_jumps};
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;

pub(super) fn export_site(ts: &TsFileFacts, local: &str) -> Option<u32> {
    ts.namespaces
        .export_name_offsets
        .iter()
        .find(|(name, _)| name == local)
        .map(|(_, offset)| *offset)
}

pub(super) fn equals_member(ts: &TsFileFacts, name: &str) -> Option<(String, String)> {
    ts.namespaces
        .import_equals_members
        .iter()
        .find(|(local, _, _)| local == name)
        .map(|(_, object, member)| (object.clone(), member.clone()))
}

pub(super) fn equals_alias(ts: &TsFileFacts, name: &str) -> Option<String> {
    ts.namespaces
        .import_equals_aliases
        .iter()
        .find(|(local, _)| local == name)
        .map(|(_, target)| target.clone())
}

pub(super) fn require_specifier<'a>(ts: &'a TsFileFacts, name: &str) -> Option<&'a str> {
    ts.namespaces
        .import_equals_requires
        .iter()
        .find(|(local, _)| local == name)
        .map(|(_, specifier)| specifier.as_str())
}

pub(super) fn depth_zero_module_load(
    ts: &TsFileFacts,
    window: &str,
    window_start: u32,
) -> Option<(String, ImportKind)> {
    if let Some((index, _)) = depth_zero_callee(ts, window, window_start) {
        let offset = window_start.checked_add(u32::try_from(index).ok()?)?;
        return specifier_operation_at_offset(ts, offset)
            .map(|(specifier, kind)| (specifier.to_string(), kind));
    }
    window
        .is_empty()
        .then(|| {
            specifier_operation_at_offset(ts, window_start)
                .map(|(specifier, kind)| (specifier.to_string(), kind))
        })
        .flatten()
}

pub(super) fn unrecorded_static_specifier(
    ts: &TsFileFacts,
    window: &str,
    window_start: u32,
) -> bool {
    unrecorded_static_specifier_with_jumps(ts, window, window_start, None)
}

pub(super) fn unrecorded_static_specifier_with_jumps(
    ts: &TsFileFacts,
    window: &str,
    window_start: u32,
    jumps: Option<&FxHashMap<usize, usize>>,
) -> bool {
    let Some((index, rest)) = depth_zero_callee_with_jumps(ts, window, window_start, jumps) else {
        return false;
    };
    let offset = window_start.saturating_add(u32::try_from(index).unwrap_or(0));
    if specifier_at_offset(ts, offset).is_some() {
        return false;
    }
    rest.strip_prefix("import")
        .or_else(|| rest.strip_prefix("require"))
        .and_then(|after| after.trim_start().strip_prefix('('))
        .is_some_and(super::load_lex::static_argument)
}

pub(super) fn specifier_at_offset(ts: &TsFileFacts, offset: u32) -> Option<&str> {
    specifier_operation_at_offset(ts, offset).map(|(specifier, _)| specifier)
}

pub(super) fn specifier_operation_at_offset(
    ts: &TsFileFacts,
    offset: u32,
) -> Option<(&str, ImportKind)> {
    if ts
        .namespaces
        .literal_require_resolve_offsets
        .binary_search(&offset)
        .is_ok()
    {
        return None;
    }
    let spans = &ts.namespaces.literal_import_spans;
    let index = spans.partition_point(|(start, ..)| *start < offset);
    spans
        .get(index)
        .filter(|(start, ..)| *start == offset)
        .map(|(_, specifier, kind)| (specifier.as_str(), *kind))
}
