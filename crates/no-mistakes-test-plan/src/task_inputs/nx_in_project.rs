//! One input as the project it applies to defines it.

use super::nx_cross::DepInput;
use super::nx_expand::Expansion;
use super::nx_fileset::{compile_scopes, expand_nx_fileset, NxProject};
use super::nx_projects::NxNode;
use super::nx_referencing::Referencing;
use super::patterns::FileSet;
use no_mistakes_core::tests::Warning;

/// Matched under the project's root, with its own named inputs over `nx.json`'s.
pub(super) fn in_project(
    node: &NxNode,
    input: &DepInput,
    from: &Referencing<'_>,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<FileSet>, String> {
    if let Some(problem) = &node.problem {
        return Err(problem.clone());
    }
    let project = NxProject {
        name: Some(&node.name),
        root: &node.root,
    };
    let name = match input {
        DepInput::Fileset(fileset) => {
            let entry = expand_nx_fileset(fileset, &project, from.file, warnings);
            let entries = entry.into_iter().collect();
            return Ok(compile_scopes(entries, &node.root, from.file, warnings));
        }
        DepInput::Named(name) => name,
    };
    let owner = if node.named_inputs.contains_key(name) {
        &node.file
    } else {
        from.nx_file
    };
    let mut named_inputs = from.workspace_inputs.clone();
    for (key, value) in &node.named_inputs {
        match value {
            Some(items) => named_inputs.insert(key.clone(), items.clone()),
            None => named_inputs.remove(key),
        };
    }
    let unreadable = node.named_inputs.get(name).is_some_and(Option::is_none);
    if unreadable || (!named_inputs.contains_key(name) && name != "default") {
        return Err(format!(
            "project `{}` does not define named input `{name}`",
            node.name
        ));
    }
    let mut expansion = Expansion::new(&named_inputs, &project, owner, warnings);
    expansion.string(name);
    let (entries, rejected) = (expansion.entries, !expansion.cross.is_empty());
    let mut sets = compile_scopes(entries, &node.root, owner, warnings);
    if rejected {
        sets.push(FileSet::everything());
    }
    Ok(sets)
}
