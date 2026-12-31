use super::{read_request_source, MaterializeContext, Path, PathBuf, Value};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::runner_config::cached_sources;
use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;

const ROOT: &[&str] = &[
    "babel.config.js",
    "babel.config.cjs",
    "babel.config.mjs",
    "babel.config.json",
    "babel.config.cts",
    "babel.config.ts",
    "babel.config.mts",
];
const RC: &[&str] = &[
    ".babelrc",
    ".babelrc.js",
    ".babelrc.cjs",
    ".babelrc.mjs",
    ".babelrc.json",
    ".babelrc.cts",
];

pub(super) struct Babel {
    root: PathBuf,
    config: Option<PathBuf>,
    rc: bool,
    roots: Option<Vec<globset::GlobMatcher>>,
}

fn find(ctx: &MaterializeContext<'_>, dir: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| dir.join(name))
        .find(|p| ctx.visible_files.is_some_and(|files| files.contains(p)))
}

impl Babel {
    pub(super) fn new(ctx: &MaterializeContext<'_>, project: &Path, options: &Value) -> Self {
        let join = |base: &Path, value: &str| {
            normalize_path(&base.join(expand_root_dir_in_value(value, project)))
        };
        let cwd = options["cwd"]
            .as_str()
            .map_or_else(|| ctx.root.to_owned(), |s| join(ctx.root, s));
        let mut root = options["root"]
            .as_str()
            .map_or_else(|| project.to_owned(), |s| join(&cwd, s));
        if matches!(
            options["rootMode"].as_str(),
            Some("upward" | "upward-optional")
        ) {
            if let Some(dir) = root
                .ancestors()
                .take_while(|d| d.starts_with(ctx.root))
                .find(|d| find(ctx, d, ROOT).is_some())
            {
                root = dir.to_owned();
            }
        }
        let config = match &options["configFile"] {
            Value::Bool(false) => None,
            Value::String(raw) => {
                let path = join(&cwd, raw);
                ctx.resolver
                    .resolve(
                        &super::super::mapper::slash_path(&path),
                        &cwd.join("package.json"),
                    )
                    .or(Some(path))
            }
            _ => find(ctx, &root, ROOT),
        };
        let defaults = config
            .as_deref()
            .and_then(super::transforms::relative_options)
            .unwrap_or_default();
        let rc = options["babelrc"]
            .as_bool()
            .or_else(|| defaults["babelrc"].as_bool())
            .unwrap_or(true);
        let (base, roots) = if options["babelrcRoots"].is_null() {
            (
                config.as_deref().and_then(Path::parent).unwrap_or(&root),
                &defaults["babelrcRoots"],
            )
        } else {
            (cwd.as_path(), &options["babelrcRoots"])
        };
        let roots = match roots {
            Value::Null => None,
            Value::Bool(true) => Some(vec![globset::Glob::new("**")
                .expect("valid glob")
                .compile_matcher()]),
            value => Some(
                value
                    .as_array()
                    .map_or(std::slice::from_ref(value), Vec::as_slice)
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(|s| {
                        globset::GlobBuilder::new(&super::super::mapper::slash_path(
                            &normalize_path(&base.join(s)),
                        ))
                        .literal_separator(true)
                        .build()
                        .ok()
                    })
                    .map(|glob| glob.compile_matcher())
                    .collect(),
            ),
        };
        Self {
            root,
            config,
            rc,
            roots,
        }
    }

    pub(super) fn inputs(&self, ctx: &MaterializeContext<'_>, dir: &Path) -> Vec<PathBuf> {
        let mut result: Vec<_> = self.config.iter().cloned().collect();
        if !self.rc {
            return result;
        }
        // Babel walks as far as the nearest package.json, then checks whether
        // the resulting directory list contains the effective Babel root.
        let mut relative = None;
        let mut enabled = false;
        for ancestor in dir.ancestors().take_while(|d| d.starts_with(ctx.root)) {
            enabled |= self
                .roots
                .as_ref()
                .map_or(ancestor == self.root, |patterns| {
                    patterns.iter().any(|p| p.is_match(ancestor))
                });
            relative = relative.or_else(|| find(ctx, ancestor, RC));
            let package = ancestor.join("package.json");
            if ctx
                .visible_files
                .is_some_and(|files| files.contains(&package))
            {
                if relative.is_none() && has_babel(&package) {
                    relative = Some(package);
                }
                break;
            }
        }
        if enabled {
            result.extend(relative);
        }
        result
    }
}

fn has_babel(package: &Path) -> bool {
    if let Some(sources) = cached_sources() {
        return sources
            .parse_json_path(package)
            .is_ok_and(|v| v.get("babel").is_some());
    }
    read_request_source(package)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v.get("babel").is_some())
}
