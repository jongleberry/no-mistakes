/// A file matched by an `import.meta.glob` call, with its optional `{ import: "name" }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GlobImportTarget {
    pub(crate) target: PathBuf,
    pub(crate) import_name: Option<String>,
    pub(crate) asset_query: bool,
}

/// How the canonical graph classified a non-relative dynamic template prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TemplatePrefixTarget {
    /// External npm package, Node builtin, protocol URL, or external `#imports` redirect.
    External,
    /// Mapped through tsconfig `paths`/`baseUrl` or a workspace package's `exports`/`imports`.
    Prefixes {
        prefixes: Vec<String>,
        package_dir: Option<PathBuf>,
        fallback_if_empty: bool,
    },
    /// Not declared in `package.json`, workspace manifests, or tsconfig `paths`.
    Undeclared,
}

pub(crate) fn record_template_prefix_target(
    map: &mut FxHashMap<String, TemplatePrefixTarget>,
    prefix: String,
    target: TemplatePrefixTarget,
) {
    match map.get_mut(&prefix) {
        Some(slot @ TemplatePrefixTarget::External) => *slot = target,
        Some(_) => {}
        None => {
            map.insert(prefix, target);
        }
    }
}
