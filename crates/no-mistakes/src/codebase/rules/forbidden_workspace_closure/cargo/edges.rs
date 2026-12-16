use super::Names;
use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Default)]
pub(super) struct Library {
    #[serde(default, rename = "proc-macro", alias = "proc_macro")]
    pub proc_macro: bool,
}

pub(super) type Specs = BTreeMap<String, Spec>;
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Spec {
    Version(String),
    Detail(Detail),
}
#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "kebab-case")]
pub(super) struct Detail {
    workspace: bool,
    path: Option<PathBuf>,
    package: Option<String>,
    version: Option<String>,
    features: Names,
    optional: bool,
    registry: Option<String>,
    #[serde(flatten)]
    source: super::git::Git,
    #[serde(alias = "default_features")]
    default_features: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub(super) struct Tables {
    dependencies: Specs,
    #[serde(alias = "build_dependencies")]
    build_dependencies: Specs,
    #[serde(alias = "dev_dependencies")]
    dev_dependencies: Specs,
}

pub(super) struct Edge {
    pub kind: &'static str,
    pub alias: String,
    pub name: String,
    pub path: Option<PathBuf>,
    pub registry: Option<String>,
    pub source: super::git::Git,
    pub requirement: Option<String>,
    pub optional: bool,
    pub features: Names,
}

impl Tables {
    pub fn collect(
        self,
        out: &mut Vec<Edge>,
        owner: &Path,
        dir: &Path,
        shared: &Specs,
        edition_2024: bool,
    ) -> Result<()> {
        for (kind, specs) in [
            ("normal", self.dependencies),
            ("build", self.build_dependencies),
            ("dev", self.dev_dependencies),
        ] {
            for (alias, spec) in specs {
                let mut detail = spec.detail();
                let base = if detail.workspace {
                    let parent = shared
                        .get(&alias)
                        .ok_or_else(|| anyhow!("unknown workspace dependency {alias}"))?
                        .detail();
                    detail.features.extend(parent.features);
                    // Workspace features are additive, including an explicit local opt-in.
                    detail.default_features = if edition_2024 {
                        detail.default_features.or(parent.default_features)
                    } else {
                        Some(
                            parent.default_features != Some(false)
                                || detail.default_features == Some(true),
                        )
                    };
                    detail.registry = parent.registry;
                    detail.source = parent.source;
                    detail.path = parent.path;
                    detail.package = parent.package;
                    detail.version = parent.version;
                    dir
                } else {
                    owner
                };
                if detail.default_features != Some(false) {
                    detail.features.insert("default".into());
                }
                let path = detail.path.map(|p| {
                    crate::config::resolve(
                        &crate::codebase::ts_resolver::normalize_path(&base.join(p)),
                        Path::new("Cargo.toml"),
                    )
                });
                out.push(Edge {
                    kind,
                    name: detail.package.unwrap_or_else(|| alias.clone()),
                    alias,
                    path,
                    registry: detail.registry,
                    source: detail.source,
                    requirement: detail.version,
                    optional: detail.optional,
                    features: detail.features,
                });
            }
        }
        Ok(())
    }
}

impl Spec {
    pub fn patches(&self, alias: &str, name: &str, url: &url::Url, unversioned: bool) -> bool {
        matches!(self, Self::Detail(d) if d.package.as_deref().unwrap_or(alias)==name && d.source.matches(url, unversioned))
    }

    fn detail(&self) -> Detail {
        match self {
            Self::Version(v) => Detail {
                version: Some(v.clone()),
                ..Default::default()
            },
            Self::Detail(d) => d.clone(),
        }
    }
}
