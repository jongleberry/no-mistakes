use super::parse::RustVisibility;
use super::resolve_index::{ModIndex, ModKey};

fn same_target(a: &ModKey, b: &ModKey) -> bool {
    a.crate_dir == b.crate_dir && a.target == b.target
}

pub(super) fn can_see(consumer: &ModKey, owner: &ModKey, vis: &RustVisibility) -> bool {
    match vis {
        RustVisibility::Public => true,
        RustVisibility::Crate => same_target(consumer, owner),
        RustVisibility::Super => {
            same_target(consumer, owner)
                && (owner.mod_path.len() <= 1
                    || consumer
                        .mod_path
                        .starts_with(&owner.mod_path[..owner.mod_path.len() - 1]))
        }
        RustVisibility::In(path) => {
            same_target(consumer, owner)
                && restriction(&owner.mod_path, path)
                    .is_some_and(|module| consumer.mod_path.starts_with(&module))
        }
    }
}

/// The module a `pub(in path)` names: `crate` is the root, `self` the owner and `super` its parent.
fn restriction(owner: &[String], path: &[String]) -> Option<Vec<String>> {
    let mut module = match path.first().map(String::as_str) {
        Some("crate") => Vec::new(),
        _ => owner.to_vec(),
    };
    for segment in path {
        match segment.as_str() {
            "crate" | "self" => {}
            "super" => {
                module.pop()?;
            }
            name => module.push(name.to_owned()),
        }
    }
    Some(module)
}

/// A glob imports only modules visible from the importing scope. The
/// visibility belongs to the declaration in its parent module.
pub(super) fn visible_module(consumer: &ModKey, child: &ModKey, idx: &ModIndex) -> bool {
    // Test-only files have module identities but no production declaration.
    let Some(visibilities) = idx.module_vis.get(child) else {
        return false;
    };
    let mut parent = child.clone();
    parent.mod_path.pop();
    visibilities
        .iter()
        .any(|vis| can_see(consumer, &parent, vis))
}
