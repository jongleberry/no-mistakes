use super::{comparison::finding, root_globs, Manifest, Options};
use anyhow::Result;
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::path::{Path, PathBuf};

/// A `package.json` whose workspaces and dependencies cannot be read.
pub struct UnparsedManifest {
    pub path: PathBuf,
    pub line: usize,
    pub error: String,
}

/// Reports unparsed manifests at or below a root: a root needs its own
/// `workspaces` and the dependencies of every manifest under it. The roots
/// are worked out from every file, so that an excluded or unreadable root
/// manifest still makes the coverage below it a root's coverage to check;
/// `keeps` says which manifests can still change their answer.
pub fn unparsed_findings(
    root: &Path,
    opts: &Options,
    manifests: &[Manifest],
    unparsed: &[UnparsedManifest],
    keeps: impl Fn(&Path) -> bool,
) -> Result<Vec<RuleFinding>> {
    let globs = root_globs(&opts.roots)?;
    let roots: Vec<_> = manifests
        .iter()
        .map(|manifest| manifest.path.as_path())
        .chain(unparsed.iter().map(|manifest| manifest.path.as_path()))
        .filter_map(Path::parent)
        .filter(|dir| globs.is_match(relative_slash_path(root, dir)))
        .collect();
    Ok(unparsed
        .iter()
        .filter(|manifest| roots.iter().any(|dir| manifest.path.starts_with(dir)))
        .filter(|manifest| keeps(&manifest.path))
        .map(|manifest| {
            let file = relative_slash_path(root, &manifest.path);
            let message = format!(
                "{file}: cannot be parsed as JSON, so its workspaces and dependencies are not checked: {}. Fix the file (JSON allows no comments), or leave out a template with the rule entry's `exclude`",
                manifest.error
            );
            finding(&file, manifest.line, "unparsed manifest".to_string(), message)
        })
        .collect())
}
