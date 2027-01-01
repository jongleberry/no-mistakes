//! Reuse the target tree, including #[path] modules and shared files.
use super::super::super::RouteScopes;
use super::Names;

pub(super) fn project(names: &Names<'_>, scopes: &mut RouteScopes) {
    if scopes.is_empty() {
        return;
    }
    let mut segments = vec![""; names.nodes.len()];
    for parent in &names.nodes {
        for (name, children) in &parent.children {
            for &child in children {
                segments[child] = name;
            }
        }
    }
    for (path, owners) in scopes {
        let Some(nodes) = names
            .mounts
            .get(path.as_path())
            .and_then(|m| m.get(&[][..]))
        else {
            continue;
        };
        for &node in nodes {
            let mut module = Vec::new();
            let mut current = node;
            while let Some(parent) = names.nodes[current].parent {
                module.push(segments[current].to_owned());
                current = parent;
            }
            module.reverse();
            owners.push((names.nodes[current].file.to_owned(), module));
        }
    }
}
