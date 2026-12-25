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
        fallback_all: bool,
    },
    /// Not declared in `package.json`, workspace manifests, or tsconfig `paths`.
    Undeclared,
}

pub(crate) fn record_template_prefix_target(
    map: &mut FxHashMap<String, TemplatePrefixTarget>,
    prefix: String,
    target: TemplatePrefixTarget,
) {
    match (map.get_mut(&prefix), target) {
        (Some(slot @ TemplatePrefixTarget::External), target) => *slot = target,
        (
            Some(TemplatePrefixTarget::Prefixes {
                prefixes,
                package_dir,
                fallback_all,
            }),
            TemplatePrefixTarget::Prefixes {
                prefixes: extra_prefixes,
                package_dir: extra_dir,
                fallback_all: extra_fallback,
            },
        ) => {
            prefixes.extend(extra_prefixes);
            prefixes.sort();
            prefixes.dedup();
            if package_dir.is_none() {
                *package_dir = extra_dir;
            }
            *fallback_all |= extra_fallback;
        }
        (Some(_), _) => {}
        (None, target) => {
            map.insert(prefix, target);
        }
    }
}

pub(crate) fn record_file_template_prefixes(
    targets: &mut FxHashMap<PathBuf, FileImportTargets>,
    importer: PathBuf,
    template_prefixes: Vec<(String, TemplatePrefixTarget)>,
) {
    if template_prefixes.is_empty() {
        return;
    }
    let entry = &mut targets.entry(importer).or_default().template_prefixes;
    for (prefix, target) in template_prefixes {
        record_template_prefix_target(entry, prefix, target);
    }
}
