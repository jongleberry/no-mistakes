use super::DotnetProjectFacts;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Adds the compile files of the static reading to an evaluation that listed
/// only some of them.
///
/// A file MSBuild listed is an evaluated member and stays definite. Every other
/// file keeps the doubts the static reading has about it.
pub(super) fn add(facts: &mut DotnetProjectFacts, stated: DotnetProjectFacts) {
    facts.build_patterns = stated.build_patterns;
    facts.copy_patterns = stated.copy_patterns;
    facts.copied_files = stated.copied_files;
    facts.build_inputs.extend(stated.build_inputs);
    facts.item_links.extend(stated.item_links);
    let listed = std::mem::replace(&mut facts.compile_files, stated.compile_files);
    let unlisted = |mut files: BTreeSet<PathBuf>| {
        files.retain(|file| !listed.contains(file));
        files
    };
    facts.speculative_files = unlisted(stated.speculative_files);
    facts.widened_compile_files = unlisted(stated.widened_compile_files);
    facts.uncertain_removed_files = unlisted(stated.uncertain_removed_files);
    facts.compile_files.extend(listed);
}
