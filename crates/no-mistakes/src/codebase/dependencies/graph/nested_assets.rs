use super::{Edge, EdgeKind, GraphEdgeBuildInputs, GraphFactDiagnostics, NodeId};
use crate::fx::FxHashSet;
use std::hash::Hash;
use std::path::{Path, PathBuf};

// Nested asset loaders share one traversal shape while keeping their own seed,
// resolution, and recursion policy. Context distinguishes different resolution
// scopes for the same file (Sass include roots); loaders without one use `()`.
pub(super) fn expand<Context, Facts, Target, LoadFacts, Resolve, Follow>(
    inputs: &GraphEdgeBuildInputs<'_>,
    assets: &mut Vec<Edge>,
    diagnostics: &mut GraphFactDiagnostics,
    mut pending: Vec<(PathBuf, Context)>,
    mut load_facts: LoadFacts,
    mut resolve: Resolve,
    follow: Follow,
) where
    Context: Clone + Eq + Hash,
    Target: AsRef<Path>,
    LoadFacts: FnMut(&Path) -> Facts,
    Resolve: FnMut(&Path, &Context, Facts) -> (Vec<Target>, Vec<String>),
    Follow: Fn(&Path) -> bool,
{
    let mut visited = FxHashSet::default();
    while let Some((path, context)) = pending.pop() {
        if !visited.insert((path.clone(), context.clone())) {
            continue;
        }
        let facts = load_facts(&path);
        let (targets, gaps) = resolve(&path, &context, facts);
        for target in targets {
            let target = target.as_ref();
            assets.push((
                NodeId::file_in(&inputs.interner, &path),
                NodeId::file_in(&inputs.interner, target),
                EdgeKind::AssetImport,
            ));
            if follow(target) {
                pending.push((target.to_owned(), context.clone()));
            }
        }
        if !gaps.is_empty() {
            diagnostics
                .component_resource_gaps
                .entry(path)
                .or_insert_with(|| gaps.join("; "));
        }
    }
}

pub(super) fn sorted_gaps<'a>(
    gaps: impl IntoIterator<Item = (&'a PathBuf, &'a String)>,
) -> impl Iterator<Item = (&'a Path, &'a str)> {
    let mut sorted: Vec<_> = gaps
        .into_iter()
        .map(|(file, gap)| (file.as_path(), gap.as_str()))
        .collect();
    sorted.sort_unstable();
    sorted.into_iter()
}
