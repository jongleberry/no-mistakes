use super::{edges, locked, SourceStore};
use anyhow::{anyhow, ensure, Result};
use globset::GlobBuilder;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    workspace: WorkspaceTable,
    package: Option<Package>,
    features: BTreeMap<String, Vec<String>>,
    #[serde(flatten)]
    deps: edges::Tables,
    target: BTreeMap<String, edges::Tables>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct WorkspaceTable {
    members: Vec<String>,
    exclude: Vec<String>,
    dependencies: edges::Specs,
    package: Option<toml::Table>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: Option<toml::Value>,
}

pub(super) struct Member {
    pub path: PathBuf,
    pub version: String,
    pub features: BTreeMap<String, Vec<String>>,
    pub edges: Vec<edges::Edge>,
}

pub(super) struct Workspace {
    pub members: BTreeMap<String, Member>,
    pub lock: locked::Lock,
}

impl Workspace {
    pub fn local(&self, e: &edges::Edge) -> bool {
        self.members
            .get(&e.name)
            .is_some_and(|m| Some(&m.path) == e.path.as_ref())
    }
}

fn read(path: &Path, root: &Path, sources: &SourceStore) -> Result<Manifest> {
    let file = super::relative_slash_path(root, path);
    let source = sources
        .read_path(path)
        .map_err(|_| anyhow!("cannot read {file}"))?;
    toml::from_str(&source).map_err(|_| anyhow!("invalid Cargo manifest {file}"))
}

fn select(dir: &Path, patterns: &[String], files: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut selected = Vec::new();
    for pattern in patterns {
        let matcher = GlobBuilder::new(pattern.trim_end_matches('/').trim_start_matches("./"))
            .literal_separator(true)
            .build()?
            .compile_matcher();
        let before = selected.len();
        for file in files.iter().filter(|f| f.ends_with("Cargo.toml")) {
            if let Ok(rel) = file.strip_prefix(dir) {
                let parent = rel.parent().unwrap_or(Path::new(""));
                if matcher.is_match(parent) && !parent.as_os_str().is_empty() {
                    selected.push(file.clone());
                }
            }
        }
        ensure!(
            selected.len() > before || pattern == ".",
            "no visible Cargo member matches {pattern}"
        );
    }
    Ok(selected)
}

pub(super) fn load(
    root: &Path,
    path: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Workspace> {
    let dir = path.parent().unwrap_or(root);
    ensure!(
        files.iter().any(|f| f == path),
        "workspace Cargo.toml is missing or outside discovery"
    );
    let mut base = read(path, root, sources)?;
    let ws = std::mem::take(&mut base.workspace);
    let mut paths = select(dir, &ws.members, files)?;
    let excluded = super::scan::build_globset(&ws.exclude)?;
    paths
        .retain(|p| !excluded.is_match(p.parent().unwrap_or(dir).strip_prefix(dir).unwrap_or(dir)));
    let mut pending: std::collections::BTreeSet<_> = paths.into_iter().collect();
    let mut members = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    if base.package.is_some() {
        pending.insert(path.to_owned());
    }
    // Path dependencies inside a workspace are implicit members unless excluded.
    while let Some(file) = pending.pop_first() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let raw = if file == path {
            std::mem::take(&mut base)
        } else {
            read(&file, root, sources)?
        };
        let (name, member) = member(raw, file, dir, &ws)?;
        for edge in &member.edges {
            if let Some(target) = &edge.path {
                if let Ok(rel) = target.strip_prefix(dir) {
                    if !excluded.is_match(rel.parent().unwrap_or(dir)) && files.contains(target) {
                        pending.insert(target.clone());
                    }
                }
            }
        }
        ensure!(
            members.insert(name.clone(), member).is_none(),
            "duplicate Cargo workspace member {name}"
        );
    }
    let lock = locked::Lock::load(dir, files, sources)?;
    Ok(Workspace { members, lock })
}

fn member(
    raw: Manifest,
    path: PathBuf,
    dir: &Path,
    ws: &WorkspaceTable,
) -> Result<(String, Member)> {
    let pkg = raw
        .package
        .ok_or_else(|| anyhow!("member missing [package]"))?;
    let version = match pkg.version {
        None => "0.0.0".to_owned(),
        Some(toml::Value::String(s)) => s,
        Some(_) => ws
            .package
            .as_ref()
            .and_then(|p| p.get("version"))
            .and_then(toml::Value::as_str)
            .ok_or_else(|| anyhow!("missing workspace version"))?
            .to_owned(),
    };
    let mut edges = Vec::new();
    for table in std::iter::once(raw.deps).chain(raw.target.into_values()) {
        table.collect(
            &mut edges,
            path.parent().unwrap_or(dir),
            dir,
            &ws.dependencies,
        )?;
    }
    Ok((
        pkg.name,
        Member {
            path,
            version,
            features: raw.features,
            edges,
        },
    ))
}
