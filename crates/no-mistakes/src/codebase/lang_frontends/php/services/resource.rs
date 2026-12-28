use super::{identifier, normalize_path, present, LangFactMap};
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
    let namespace = present(definition.get("namespace"))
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
    ensure!(
        !facts.files.contains_key(&folder),
        "expected a resource directory, got file {raw}"
    );
    let excludes = exclusions(dir, present(definition.get("exclude")))?;
    let mut found = false;
    let mut result = Ok(());
    // Failed reads never enter facts.files. Check the same exclusions and
    // class-name rules for both inventories, keeping all readable matches.
    let readable = facts
        .files
        .range(folder.clone()..)
        .take_while(|(p, _)| p.starts_with(&folder))
        .map(|(path, file)| (path, file.php_names.as_ref()));
    let unread = facts
        .unread_files
        .range(folder.clone()..)
        .take_while(|p| p.starts_with(&folder))
        .map(|path| (path, None));
    for (path, names) in readable.chain(unread) {
        if !path.extension().is_some_and(|ext| ext == "php") {
            continue;
        }
        found = true;
        if path.ancestors().any(|ancestor| excludes.is_match(ancestor)) {
            continue;
        }
        let relative = path.strip_prefix(&folder)?.with_extension("");
        let suffix = RepoPath::slash_os_display(&relative);
        // Symfony ignores files such as Config.inc.php before class lookup.
        if !suffix.split('/').all(identifier) {
            continue;
        }
        let name = format!("{prefix}{}", suffix.replace('/', ".").to_ascii_lowercase());
        if names.is_some_and(|names| names.declarations.contains(&name)) {
            classes.push(path.clone());
        } else if result.is_ok() {
            result = Err(anyhow::anyhow!("missing PSR-4 declaration for {name}"));
        }
    }
    ensure!(found, "no PHP inventory for resource {raw}");
    result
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
            // Only the configured suffix is a glob. Checkout components are literal.
            let base = dir
                .ancestors()
                .find(|base| path.starts_with(base))
                .context("exclude outside path root")?;
            let literal = globset::escape(&RepoPath::slash_os_display(base));
            let suffix = RepoPath::slash_os_display(path.strip_prefix(base)?);
            let glob = if suffix.is_empty() {
                literal
            } else {
                format!("{}/{suffix}", literal.trim_end_matches('/'))
            };
            builder.add(GlobBuilder::new(&glob).literal_separator(true).build()?);
        }
    }
    Ok(builder.build()?)
}
