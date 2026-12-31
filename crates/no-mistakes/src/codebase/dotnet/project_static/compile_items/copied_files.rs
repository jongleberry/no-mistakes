use super::{attribute, compile_patterns, scope, BTreeMap, BTreeSet, Node, Path, PathBuf};
use crate::codebase::dotnet::types::{CopyAction, CopyPattern};
use crate::codebase::dotnet::{msbuild_paths::has_msbuild_expression, DotnetProjectFacts};

impl DotnetProjectFacts {
    // Keep deleted candidates out of Compile and test discovery.
    pub(crate) fn match_changed_copies(
        &mut self,
        changed: &[PathBuf],
        sources: &super::SourceStore,
    ) {
        let missing: Vec<_> = changed
            .iter()
            .filter(|p| sources.inventory().id_for_path(p).is_none())
            .cloned()
            .collect();
        if !missing.is_empty() {
            let inputs = self.build_patterns.files(&self.project_dir, &missing);
            self.build_inputs
                .extend(missing.into_iter().filter(|p| inputs.contains(p)));
        }
        self.copied_files
            .extend(evaluate(&self.project_dir, &self.copy_patterns, changed));
    }
}

impl super::Items<'_> {
    pub(super) fn record_copy(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        let Some(pattern) = copy_item(item, uncertainty) else {
            return;
        };
        self.item_operations += 1;
        // Target items execute after all static items, including imports.
        if scope::inside_target(item) {
            self.metadata.resources.targets.push(pattern);
        } else {
            self.metadata.copy_patterns.push(pattern);
        }
    }

    pub(super) fn finish_copies(&mut self) {
        self.metadata
            .copy_patterns
            .append(&mut self.metadata.resources.targets);
        self.metadata.copied_files =
            evaluate(self.directory, &self.metadata.copy_patterns, self.inventory);
    }
}

fn copy_item(item: Node<'_, '_>, uncertainty: u8) -> Option<CopyPattern> {
    let kind = ["None", "Content", "EmbeddedResource"]
        .into_iter()
        .find(|kind| item.tag_name().name().eq_ignore_ascii_case(kind))?;
    let (paths, action) = if let Some(paths) = attribute(item, "Remove") {
        if uncertainty != 0 || has_msbuild_expression(paths) {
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
