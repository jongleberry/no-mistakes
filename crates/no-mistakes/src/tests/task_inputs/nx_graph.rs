//! Nx project dependencies from `package.json` and `implicitDependencies`. Nx also infers them
//! from source imports, which are not read here.

use super::nx_project_patterns::matching;
use super::nx_projects::NxNode;
use std::collections::BTreeSet;

/// What a walk could not follow.
#[derive(Debug, Default)]
pub(super) struct Gaps {
    /// Why the set of dependencies may be short.
    pub(super) problems: BTreeSet<String>,
    /// Exclusions that removed nothing.
    pub(super) kept: BTreeSet<String>,
}

/// Every project `start` depends on, directly or through others, without `start` itself.
/// Each project is read once, so cycles end.
pub(super) fn dependencies(nodes: &[NxNode], start: &NxNode, gaps: &mut Gaps) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    let mut queue = vec![start];
    while let Some(node) = queue.pop() {
        for index in direct(nodes, node, gaps) {
            if nodes[index].root != start.root && found.insert(index) {
                queue.push(&nodes[index]);
            }
        }
    }
    found
}

fn direct(nodes: &[NxNode], node: &NxNode, gaps: &mut Gaps) -> BTreeSet<usize> {
    gaps.problems.extend(node.problem.clone());
    gaps.problems.extend(node.bad_list.clone());
    let mut out = BTreeSet::new();
    for (name, spec) in &node.package_deps {
        let found = package_targets(nodes, node, name, spec);
        let may_be_local = spec.starts_with("workspace:") || nodes.iter().any(|n| n.unnamed);
        if found.is_empty() && may_be_local {
            gaps.problems.insert(format!(
                "dependency `{name}` of `{}` cannot be matched to a project",
                node.file
            ));
        }
        out.extend(found);
    }

    let (excluded, included): (Vec<&str>, Vec<&str>) = node
        .implicit
        .iter()
        .map(String::as_str)
        .partition(|pattern| pattern.starts_with('!'));
    let matched = matching(nodes, &included, true);
    for pattern in matched.unmatched.iter().chain(&matched.unreadable) {
        gaps.problems.insert(format!(
            "implicit dependency `{pattern}` in `{}` names no readable project",
            node.file
        ));
    }
    out.extend(matched.projects);
    // An exclusion also removes a dependency `package.json` declares.
    let excluded: Vec<&str> = excluded.iter().map(|pattern| &pattern[1..]).collect();
    let removed = matching(nodes, &excluded, true);
    for pattern in &removed.unreadable {
        gaps.kept.insert(format!(
            "implicit dependency exclusion `!{pattern}` in `{}` cannot be read",
            node.file
        ));
    }
    out.retain(|index| !removed.projects.contains(index));
    out
}

/// The projects one `package.json` dependency names. Versions are not compared, so a registry
/// range for a workspace package's name still counts.
fn package_targets(nodes: &[NxNode], node: &NxNode, name: &str, spec: &str) -> Vec<usize> {
    // `workspace:other@*` installs `other` under `name`.
    let alias = spec
        .strip_prefix("workspace:")
        .and_then(|rest| rest.rsplit_once('@'))
        .map(|(alias, _)| alias)
        .filter(|alias| !alias.is_empty());
    let path = spec
        .strip_prefix("file:")
        .or_else(|| spec.strip_prefix("link:"))
        .map(|path| {
            let joined = match node.root.as_str() {
                "" => path.to_string(),
                root => format!("{root}/{path}"),
            };
            no_mistakes_invocation::RepoPath::normalize_posix_relative(&joined)
        });
    let wanted = alias.unwrap_or(name);
    (0..nodes.len())
        .filter(|&index| {
            let other = &nodes[index];
            other.package_name.as_deref() == Some(wanted)
                || path.as_deref() == Some(other.root.as_str())
        })
        .collect()
}
