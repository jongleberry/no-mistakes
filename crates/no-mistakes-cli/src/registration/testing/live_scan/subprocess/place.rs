//! Scan-root classification for `cwd`, a shell `cd`, and a package-manager directory.
use super::super::provenance::{classify, Verdict};
use super::command::OptionsSlot;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::PathOrigin;
pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::subprocess::place::{
    live_message, owned_shift, shell_place, Directory,
};
pub(super) fn directory(
    facts: &TsFileFacts,
    offset: u32,
    options: OptionsSlot,
    fixture_dirs: &[&str],
) -> Directory {
    let OptionsSlot::Object(index) = options else {
        return match options {
            OptionsSlot::Unknown => Directory::Unresolved,
            _ => Directory::Live,
        };
    };
    match cwd_origin(facts, offset, index) {
        Some(origin) => match classify(Some(origin), fixture_dirs) {
            Verdict::Allowed => Directory::Allowed,
            Verdict::Live(_) => Directory::Live,
            Verdict::Unresolved(_) => Directory::Unresolved,
        },
        None if object_closed(facts, offset, index) => Directory::Live,
        None => Directory::Unresolved,
    }
}

fn object_closed(facts: &TsFileFacts, offset: u32, index: usize) -> bool {
    facts
        .module_bindings
        .as_deref()
        .and_then(|bindings| bindings.path_provenance.as_deref())
        .and_then(|provenance| provenance.arg_closed_objects.get(&offset))
        .is_some_and(|indexes| indexes.contains(&index))
}

fn cwd_origin(facts: &TsFileFacts, offset: u32, index: usize) -> Option<&PathOrigin> {
    facts
        .module_bindings
        .as_deref()?
        .path_provenance
        .as_deref()?
        .arg_member_paths
        .get(&offset)?
        .iter()
        .find_map(|(member_index, key, origin)| {
            (*member_index == index && key == "cwd").then_some(origin)
        })
}
