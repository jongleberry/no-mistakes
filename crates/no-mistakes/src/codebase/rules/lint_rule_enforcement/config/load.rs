use super::{allowed_keys, flat, layer, Object, StaticConfig};
use crate::codebase::rules::lint_rule_enforcement::{Linter, Options, SourceStore};
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};

const MAX_CONFIG_VISITS: usize = 128;

pub(in crate::codebase::rules::lint_rule_enforcement) fn load(
    root: &Path,
    options: &Options,
    sources: &SourceStore,
) -> Result<StaticConfig> {
    let root = root.canonicalize()?;
    let path = crate::config::resolve(&root, &options.config_file);
    match options.linter.context("missing linter")? {
        Linter::Oxlint => {
            let mut config = StaticConfig::default();
            let mut remaining = MAX_CONFIG_VISITS;
            load_oxlint(
                &root,
                &path,
                sources,
                &mut BTreeSet::new(),
                &mut remaining,
                &mut config,
            )?;
            Ok(config)
        }
        kind @ (Linter::Legacy | Linter::Biome) => {
            let path = within(&root, &path)?;
            super::additional::parse(&root, &path, &sources.read_path(&path)?, kind)
        }
        Linter::Eslint => {
            let path = within(&root, &path)?;
            let text = sources.read_path(&path)?;
            let layers = flat::parse(&path, &text)?;
            Ok(StaticConfig {
                levels: layers,
                kind: Some(Linter::Eslint),
            })
        }
    }
}

fn within(root: &Path, path: &Path) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    ensure!(
        canonical.starts_with(root) && canonical == path,
        "config must be a repository file with no symlink components"
    );
    Ok(canonical)
}

fn load_oxlint(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    active: &mut BTreeSet<PathBuf>,
    remaining: &mut usize,
    config: &mut StaticConfig,
) -> Result<()> {
    ensure!(
        *remaining > 0,
        "lint config inheritance expands too many files"
    );
    *remaining -= 1;
    let path = within(root, path)?;
    ensure!(
        matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("json" | "jsonc")
        ),
        "expected JSON or JSONC"
    );
    ensure!(
        active.len() < 32 && active.insert(path.clone()),
        "cyclic or too deeply nested extends"
    );
    let parent = path.with_file_name("");
    let text = sources.read_path(&path)?;
    let parsed: Option<Value> = jsonc_parser::parse_to_serde_value(&text, &Default::default())?;
    let object = parsed
        .as_ref()
        .and_then(Value::as_object)
        .context("expected config object")?;
    // Category defaults precede explicit core rules. Built-in plugins and
    // environment settings neither select files nor override those rules.
    allowed_keys(
        object,
        &[
            "$schema",
            "rules",
            "extends",
            "overrides",
            "env",
            "globals",
            "plugins",
            "categories",
            "settings",
            "options",
        ],
    )?;
    for entry in array(object, "extends")? {
        let name = entry.as_str().context("expected relative extends path")?;
        let extended = resolve_extend(root, &parent, name)?;
        let mut inherited = StaticConfig::default();
        load_oxlint(root, &extended, sources, active, remaining, &mut inherited)?;
        // Inherited path overrides require the linter's merge and rebasing semantics.
        ensure!(
            inherited
                .levels
                .iter()
                .all(|layer| matches!(layer.files, super::Scope::All)),
            "unsupported inherited overrides"
        );
        config.levels.extend(inherited.levels);
    }
    // Oxlint inherits rules through extends, but uses only the root globals.
    let mut base = layer(object, false)?;
    if active.len() > 1 {
        base.globals.clear();
    }
    config.levels.push(base);
    for entry in array(object, "overrides")? {
        let entry = entry.as_object().context("expected override object")?;
        allowed_keys(entry, &["files", "excludeFiles", "rules"])?;
        ensure!(entry.contains_key("files"), "missing override files");
        let mut override_layer = layer(entry, false)?;
        let directory = crate::codebase::ts_source::relative_slash_path(root, &parent);
        if !directory.is_empty() && directory != "." {
            override_layer.directory = format!("{directory}/");
        }
        config.levels.push(override_layer);
    }
    active.remove(&path);
    Ok(())
}

fn resolve_extend(root: &Path, parent: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty() && !name.contains(['\\', ':']),
        "unsupported extends path"
    );
    let relative = Path::new(name);
    let mut normalized = parent.to_path_buf();
    for component in relative.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir if normalized != root => {
                normalized.pop();
            }
            Component::Normal(segment) => normalized.push(segment),
            _ => anyhow::bail!("extends must stay within the repository"),
        }
    }
    ensure!(
        parent.join(relative).canonicalize()? == normalized,
        "unsupported symlink in extends path"
    );
    Ok(normalized)
}

fn array<'a>(object: &'a Object, key: &str) -> Result<&'a [Value]> {
    object.get(key).map_or(Ok(&[]), |value| {
        value
            .as_array()
            .map(Vec::as_slice)
            .context("expected an array")
    })
}
