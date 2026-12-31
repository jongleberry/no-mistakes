use super::{MaterializeContext, Path, PathBuf, Value};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;
use no_mistakes_testing_engine::vitest_project_merge::TransformInputs;

pub(crate) const ROOT: &[&str] = &[
    "babel.config.js",
    "babel.config.cjs",
    "babel.config.mjs",
    "babel.config.json",
    "babel.config.cts",
    "babel.config.ts",
    "babel.config.mts",
];
pub(crate) const RC: &[&str] = &[
    ".babelrc",
    ".babelrc.js",
    ".babelrc.cjs",
    ".babelrc.mjs",
    ".babelrc.json",
    ".babelrc.cts",
];

pub(super) struct Babel {
    root: PathBuf,
    search: Vec<PathBuf>,
    config: Option<PathBuf>,
    possible_config: Option<PathBuf>,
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
    pub(super) fn new(
        ctx: &MaterializeContext<'_>,
        project: &Path,
        options: &Value,
        configs: &mut super::files::Configs,
    ) -> Self {
        let join = |base: &Path, value: &str| {
            normalize_path(&base.join(expand_root_dir_in_value(value, project)))
        };
        let cwd = options["cwd"]
            .as_str()
            .map_or_else(|| ctx.root.to_owned(), |s| join(ctx.root, s));
        let mut root = options["root"]
            .as_str()
            .map_or_else(|| project.to_owned(), |s| join(&cwd, s));
        let mut search = Vec::new();
        {
            let upward = matches!(
                options["rootMode"].as_str(),
                Some("upward" | "upward-optional")
            );
            for dir in root.ancestors().take_while(|d| d.starts_with(ctx.root)) {
                search.push(dir.to_owned());
                if !upward || find(ctx, dir, ROOT).is_some() {
                    break;
                }
            }
            if let Some(found) = search.last().filter(|dir| find(ctx, dir, ROOT).is_some()) {
                root = found.clone();
            }
        }
        if options["configFile"].is_string() || options["configFile"] == false {
            search.clear();
        }
        // The literal reader retains a known configFile before a dynamic spread
        // as a candidate alongside the default search.
        let possible_config = options["configFile"][0].as_str().map(|s| join(&cwd, s));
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
            .and_then(|p| configs.options(ctx, p))
            .unwrap_or(&Value::Null);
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
            search,
            config,
            possible_config,
            rc,
            roots,
        }
    }

    pub(super) fn inputs(
        &self,
        ctx: &MaterializeContext<'_>,
        dir: &Path,
        replay: &mut TransformInputs,
        configs: &mut super::files::Configs,
    ) -> Vec<PathBuf> {
        replay.roots.clone_from(&self.search);
        let mut result: Vec<_> = self
            .config
            .iter()
            .chain(&self.possible_config)
            .cloned()
            .collect();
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
            if relative.is_none() {
                replay.relative.push(ancestor.to_owned());
            }
            relative = relative.or_else(|| find(ctx, ancestor, RC));
            let package = ancestor.join("package.json");
            if ctx
                .visible_files
                .is_some_and(|files| files.contains(&package))
            {
                if relative.is_none() && configs.options(ctx, &package).is_some() {
                    relative = Some(package);
                }
                break;
            }
        }
        if enabled {
            result.extend(relative);
        } else {
            replay.relative.clear();
        }
        result
    }
}
