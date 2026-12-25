use super::checks::Exemptions;
use super::package_glob::PackageGlob;
use super::registry::{invalid_glob, Registry};
use super::{push, CooldownEntry, CooldownPolicy, FileKind, Issue};

fn location(update_index: Option<usize>, key: &str) -> String {
    match update_index {
        Some(index) => format!("updates[{index}].cooldown.{key}"),
        None => format!("cooldown.{key}"),
    }
}

fn collect<'a>(
    issues: &mut Vec<Issue>,
    entries: &'a [CooldownEntry],
    registry: &Registry,
    key_location: &'a str,
    multiple: bool,
) -> Exemptions<'a> {
    let named = multiple.then_some(key_location);
    let mut exemptions = Exemptions::default();
    for entry in entries {
        match entry {
            CooldownEntry::Pattern(pattern) => {
                exemptions.insert(issues, FileKind::Dependabot, pattern, registry, named);
            }
            CooldownEntry::Other => push(
                issues,
                FileKind::Dependabot,
                key_location,
                "must be a string glob pattern",
            ),
        }
    }
    exemptions
}

fn collect_include<'a>(
    issues: &mut Vec<Issue>,
    entries: &'a [CooldownEntry],
    key_location: &'a str,
    multiple: bool,
) -> Exemptions<'a> {
    let named = multiple.then_some(key_location);
    let mut exemptions = Exemptions::default();
    for entry in entries {
        match entry {
            CooldownEntry::Pattern(pattern) => {
                if PackageGlob::is_glob(pattern) {
                    match PackageGlob::new(pattern) {
                        Some(glob) => exemptions.globs.push(glob),
                        None => invalid_glob(issues, FileKind::Dependabot, pattern, named),
                    }
                } else {
                    exemptions.exact.insert(pattern);
                }
            }
            CooldownEntry::Other => push(
                issues,
                FileKind::Dependabot,
                key_location,
                "must be a string glob pattern",
            ),
        }
    }
    exemptions
}

pub(super) fn dependabot(
    issues: &mut Vec<Issue>,
    cooldown: &CooldownPolicy,
    registry: &Registry,
    update_index: Option<usize>,
) {
    let multiple = update_index.is_some();
    let exclude_location = location(update_index, "exclude");
    let exemptions = collect(
        issues,
        &cooldown.entries,
        registry,
        &exclude_location,
        multiple,
    );
    let include_location = location(update_index, "include");
    let includes = collect_include(issues, &cooldown.include, &include_location, multiple);
    for name in registry.permanent.keys() {
        let delayed = includes.is_empty() || includes.covers(name);
        if delayed && !exemptions.covers(name) {
            push(
                issues,
                FileKind::Dependabot,
                name,
                &format!("is not covered by npm {exclude_location}"),
            );
        }
    }
}
