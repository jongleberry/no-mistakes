use super::{attribute, compile_patterns, scope, BTreeMap, BTreeSet, Node, Path, PathBuf};
use crate::codebase::dotnet::types::{CopyAction, CopyPattern};
use crate::codebase::dotnet::{msbuild_paths::has_msbuild_expression, DotnetProjectFacts};
use roxmltree::Document;

impl DotnetProjectFacts {
    // A deleted path is absent from the inventory. Only copy declarations
    // should see these candidates, never Compile or test discovery.
    pub(crate) fn match_changed_copies(&mut self, changed: &[PathBuf]) {
        self.copied_files
            .extend(evaluate(&self.project_dir, &self.copy_patterns, changed));
    }
}

pub(super) fn collect(
    project: &Document<'_>,
    directory: &Path,
    inventory: &[PathBuf],
    mut patterns: Vec<CopyPattern>,
) -> (BTreeSet<PathBuf>, Vec<CopyPattern>) {
    // MSBuild evaluates static items before executing targets. Keep that order
    // for both inventory matching and replay against deleted paths.
    if attribute(project.root_element(), "Sdk").is_none() {
        patterns.clear();
    }
    let mut target_patterns = Vec::new();
    for item in project.descendants().filter(Node::is_element) {
        let Some(pattern) = copy_item(item) else {
            continue;
        };
        if scope::inside_target(item) {
            target_patterns.push(pattern);
        } else {
            patterns.push(pattern);
        }
    }
    patterns.extend(target_patterns);
    let files = evaluate(directory, &patterns, inventory);
    (files, patterns)
}

fn copy_item(item: Node<'_, '_>) -> Option<CopyPattern> {
    let kind = ["None", "Content", "EmbeddedResource"]
        .into_iter()
        .find(|kind| item.tag_name().name().eq_ignore_ascii_case(kind))?;
    if !item
        .parent_element()?
        .tag_name()
        .name()
        .eq_ignore_ascii_case("ItemGroup")
    {
        return None;
    }
    let scope = scope::classify_scope(item);
    if scope == scope::Scope::Disabled {
        return None;
    }
    let (paths, action) = if let Some(paths) = attribute(item, "Remove") {
        if scope != scope::Scope::Active || has_msbuild_expression(paths) {
            return None;
        }
        (paths, CopyAction::Remove)
    } else if let Some(paths) = attribute(item, "Include") {
        (
            paths,
            CopyAction::Include {
                // Embedded resources travel inside the assembly even when
                // MSBuild never copies a loose file to the output directory.
                copies: kind == "EmbeddedResource" || copies_to_output(item),
            },
        )
    } else {
        (
            attribute(item, "Update").filter(|_| copies_to_output(item))?,
            CopyAction::Update,
        )
    };
    Some(CopyPattern {
        kind,
        action,
        paths: paths.to_owned(),
        exclude: attribute(item, "Exclude").map(str::to_owned),
    })
}

#[derive(Default)]
struct CopyState {
    copied: BTreeSet<PathBuf>,
    removed: BTreeSet<PathBuf>,
}

fn evaluate(
    directory: &Path,
    patterns: &[CopyPattern],
    inventory: &[PathBuf],
) -> BTreeSet<PathBuf> {
    // Literal copies can name files outside the inventory. Match removals
    // against every candidate, including those named by a later Update.
    let mut candidates = Vec::new();
    let mut operations = Vec::new();
    for pattern in patterns {
        let matches = match pattern.action {
            CopyAction::Remove | CopyAction::Include { copies: false } => None,
            _ => {
                let paths = matches_for_item(
                    directory,
                    &pattern.paths,
                    pattern.exclude.as_deref(),
                    inventory,
                );
                candidates.extend(paths.iter().cloned());
                Some(paths)
            }
        };
        operations.push((pattern, matches));
    }
    let mut states = BTreeMap::<_, CopyState>::new();
    for (pattern, matches) in operations {
        let state = states.entry(pattern.kind).or_default();
        let matches = matches.unwrap_or_else(|| {
            matches_for_item(
                directory,
                &pattern.paths,
                pattern.exclude.as_deref(),
                &candidates,
            )
        });
        match pattern.action {
            CopyAction::Remove => {
                state.removed.extend(matches);
                state.copied.retain(|path| !state.removed.contains(path));
            }
            CopyAction::Include { copies } => {
                for path in matches {
                    state.removed.remove(&path);
                    if copies {
                        state.copied.insert(path);
                    }
                }
            }
            // Update can refer to an implicit SDK item, but cannot recreate a removed one.
            CopyAction::Update => state
                .copied
                .extend(matches.difference(&state.removed).cloned()),
        }
    }
    states
        .into_values()
        .flat_map(|state| state.copied)
        .collect()
}

fn matches_for_item(
    directory: &Path,
    paths: &str,
    exclude: Option<&str>,
    inventory: &[PathBuf],
) -> BTreeSet<PathBuf> {
    let mut files = expand_paths(directory, Some(paths), inventory);
    if files.is_empty() || exclude.is_none() {
        return files;
    }
    let matches: Vec<_> = files.iter().cloned().collect();
    let excluded = expand_paths(directory, exclude, &matches);
    files.retain(|file| !excluded.contains(file));
    files
}

fn expand_paths(directory: &Path, paths: Option<&str>, inventory: &[PathBuf]) -> BTreeSet<PathBuf> {
    paths
        .into_iter()
        .flat_map(|paths| paths.split(';'))
        .map(str::trim)
        .filter(|path| !path.is_empty() && !has_msbuild_expression(path))
        .flat_map(|path| compile_patterns::expand(directory, path, inventory))
        .collect()
}

fn copies_to_output(item: Node<'_, '_>) -> bool {
    let key = "CopyToOutputDirectory";
    attribute(item, key)
        .into_iter()
        .chain(
            item.children()
                .filter(|child| {
                    child.tag_name().name().eq_ignore_ascii_case(key)
                        && scope::classify_scope(*child) != scope::Scope::Disabled
                })
                .filter_map(|child| child.text()),
        )
        .any(|value| {
            ["Always", "PreserveNewest", "IfDifferent"]
                .iter()
                .any(|mode| value.trim().eq_ignore_ascii_case(mode))
        })
}
