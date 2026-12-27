use super::{normalize_path, LangFactMap};
use anyhow::{ensure, Context, Result};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_invocation::RepoPath;
use serde_yaml::Value;
use std::path::{Path, PathBuf};

pub(super) fn expand(
    id: &str,
    resource: &Value,
    definition: &Value,
    dir: &Path,
    facts: &LangFactMap,
    classes: &mut Vec<PathBuf>,
) -> Result<()> {
    let raw = resource.as_str().context("expected resource directory")?;
    ensure!(
        !raw.is_empty()
            && !raw.contains(['%', '*', '?', '[', '{', '\\'])
            && !Path::new(raw).is_absolute(),
        "unsupported resource {raw}"
    );
    let namespace = definition
        .get("namespace")
        .map_or(Some(id), Value::as_str)
        .context("expected namespace")?;
    ensure!(
        namespace.ends_with('\\') && !namespace.contains('%'),
        "invalid PSR-4 namespace"
    );
    let prefix = namespace
        .trim_start_matches('\\')
        .replace('\\', ".")
        .to_ascii_lowercase();
    let folder = normalize_path(&RepoPath::resolve_os_path(dir, raw));
    let excludes = exclusions(dir, definition.get("exclude"))?;
    let mut found = false;
    for (path, file) in facts
        .files
        .range(folder.clone()..)
        .take_while(|(p, _)| p.starts_with(&folder))
    {
        if !path.extension().is_some_and(|ext| ext == "php") {
            continue;
        }
        found = true;
        if path.ancestors().any(|ancestor| excludes.is_match(ancestor)) {
            continue;
        }
        let relative = path.strip_prefix(&folder)?.with_extension("");
        let suffix = RepoPath::slash_os_display(&relative)
            .replace('/', ".")
            .to_ascii_lowercase();
        let name = format!("{prefix}{suffix}");
        ensure!(
            file.php_names
                .as_ref()
                .context("unparsed PHP resource")?
                .declarations
                .contains(&name),
            "missing PSR-4 declaration for {name}"
        );
        classes.push(path.clone());
    }
    ensure!(found, "no PHP inventory for resource {raw}");
    Ok(())
}

fn exclusions(dir: &Path, exclude: Option<&Value>) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    if let Some(value) = exclude {
        let patterns = value
            .as_sequence()
            .map_or(std::slice::from_ref(value), Vec::as_slice);
        for pattern in patterns {
            let raw = pattern.as_str().context("expected exclude path")?;
            ensure!(
                !raw.is_empty() && !raw.contains(['%', '\\']) && !Path::new(raw).is_absolute(),
                "unsupported exclude {raw}"
            );
            let path = normalize_path(&RepoPath::resolve_os_path(dir, raw));
            let glob = RepoPath::slash_os_display(&path);
            builder.add(GlobBuilder::new(&glob).literal_separator(true).build()?);
        }
    }
    Ok(builder.build()?)
}
