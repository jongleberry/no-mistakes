//! A configured local transformer is itself a runner input. Wrappers that load
//! babel-jest, or cannot be read, also inherit its Babel lookup.
use super::{files, lookup::Babel, MaterializeContext, Path, PathBuf, Value};
mod wrapper;

#[derive(Default)]
pub(super) struct Transformer {
    pub(super) babel: Vec<Babel>,
    pub(super) module: Option<PathBuf>,
}

impl Transformer {
    pub(super) fn new(
        ctx: &MaterializeContext<'_>,
        root: &Path,
        value: &Value,
        configs: &mut files::Configs,
    ) -> Option<Self> {
        let name = value.as_str().or_else(|| value[0].as_str());
        if name.is_none_or(|s| s == "babel-jest" || s.contains("/babel-jest/")) {
            return Some(Self {
                babel: lookups(ctx, root, &value[1], configs),
                module: None,
            });
        }
        let name = super::super::mapper::expand_root_dir_in_value(name?, root);
        let from = no_mistakes_invocation::RepoPath::resolve_os_path(root, "jest.config.js");
        let module = files::local(ctx, &from, &name)?;
        let mut babel = Vec::new();
        let mut next = Some((module.clone(), String::from("default")));
        let mut seen = std::collections::BTreeSet::new();
        let mut called = false;
        while let Some((path, export)) = next.take() {
            let read = (seen.len() < 32 && seen.insert(path.clone()))
                .then(|| wrapper::read(ctx, &path, &export))
                .flatten();
            let Some((loads, options, forwarded)) = read else {
                files::unread(&path);
                babel.extend(lookups(ctx, root, &value[1], configs));
                babel.extend(lookups(ctx, root, &Value::Null, configs));
                break;
            };
            next = forwarded;
            if loads && options.is_empty() && !called {
                babel.extend(lookups(ctx, root, &value[1], configs));
            }
            called |= !options.is_empty();
            for option in options {
                babel.extend(lookups(ctx, root, &option, configs));
            }
            if called && !loads && next.is_none() {
                files::unread(&path);
                babel.extend(lookups(ctx, root, &Value::Null, configs));
            }
        }
        Some(Self {
            babel,
            module: Some(module),
        })
    }
}

// A spread may replace any subset of these three paths independently.
// Expand at most eight combinations once per transform, never per file.
fn lookups(
    ctx: &MaterializeContext<'_>,
    root: &Path,
    options: &Value,
    configs: &mut files::Configs,
) -> Vec<Babel> {
    let mut candidates = vec![options.clone()];
    for key in ["cwd", "root", "configFile"] {
        if let Some(previous) = options[key].as_array().and_then(|a| a.first()) {
            for index in 0..candidates.len() {
                let mut earlier = candidates[index].clone();
                earlier[key] = previous.clone();
                candidates[index][key] = Value::Null;
                candidates.push(earlier);
            }
        }
    }
    candidates
        .iter()
        .map(|options| Babel::new(ctx, root, options, configs))
        .collect()
}
