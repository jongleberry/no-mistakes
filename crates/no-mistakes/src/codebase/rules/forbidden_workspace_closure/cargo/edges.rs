use super::Names;
use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
                    detail.default_features = Some(
                        parent.default_features != Some(false)
                            || detail.default_features == Some(true),
                    );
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
