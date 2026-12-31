//! babel-jest passes Jest's rootDir as root and the invocation directory as cwd.
mod files;
#[doc(hidden)]
pub mod lookup;
mod returns;
mod transformer;
pub(super) mod transforms;
pub(super) use transforms::Transforms;

use super::materialize::MaterializeContext;
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::types::ConfigProject;
use no_mistakes_testing_engine::vitest_project_merge::RunConfig;
use regress::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn record(
    ctx: &MaterializeContext<'_>,
    root: &Path,
    roots: &[PathBuf],
    mut transforms: Transforms,
    project: &mut ConfigProject,
) {
    let Some(files) = ctx.visible_files else {
        return;
    };

    transforms.unknown |= transforms.unknown_preset;
    if let Some(name) = &transforms.preset {
        let name = super::mapper::expand_root_dir_in_value(name, root);
        if let Some(path) = preset_path(ctx, root, &name) {
            let preset = preset(ctx, &path, &name).unwrap_or_else(|| Transforms {
                unknown: true,
                ..Default::default()
            });
            project.run_config = RunConfig::with_imported(
                project.run_config.take(),
                vec![relative_slash_path(ctx.root, &path)],
            );
            if preset.unknown || preset.unknown_preset {
                files::unread(&path);
                transforms.unknown = true;
            }
            if transforms.ignore.is_none() {
                transforms.ignore = preset.ignore;
            }
            if let Some(entries) = preset.entries {
                let own = transforms.entries.get_or_insert_default();
                for entry in entries {
                    if !own.iter().any(|(key, _)| key == &entry.0) {
                        own.push(entry);
                    }
                }
            }
        } else {
            // A checkout may omit installed dependencies. Keep Babel candidates
            // without marking unrelated queries partial for an absent package.
            if name.starts_with('.') || Path::new(&name).is_absolute() {
                files::unread(&ctx.root.join(ctx.raw_config));
            }
            transforms.unknown = true;
        }
    }
    let mut entries = transforms
        .entries
        .unwrap_or_else(|| vec![(r"\.[jt]sx?$".into(), Value::from("babel-jest"))]);
    // Add the conservative fallback only after real property overwrites.
    if transforms.unknown {
        entries.push((".*".into(), Value::Null));
    }
    let mut configs = files::Configs::default();
    let rules = entries
        .iter()
        .filter_map(|(pattern, value)| {
            let mut babel = transformer::Transformer::new(ctx, root, value, &mut configs);
            // A known match must retain both its own inputs and the possible default.
            if transforms.unknown && !value.is_null() {
                let fallback = lookup::Babel::new(ctx, root, &Value::Null, &mut configs);
                babel
                    .get_or_insert_with(Default::default)
                    .babel
                    .push(fallback);
            }
            Some((Regex::new(pattern).ok()?, babel))
        })
        .collect::<Vec<_>>();
    if !rules.iter().any(|(_, babel)| babel.is_some()) {
        return;
    }
    let ignores = transforms
        .ignore
        .into_iter()
        .flatten()
        .filter_map(|s| Regex::new(&super::mapper::expand_root_dir_in_value(&s, root)).ok())
        .collect::<Vec<_>>();
    let mut cache = HashMap::new();
    // Match discovery scope before running regexes or allocating per-file keys.
    // A project can also name setup files outside all its discovery roots.
    let setups = project
        .vitest_setup
        .iter()
        .filter_map(|s| s.resolved_path.as_ref());
    let modules = files
        .iter()
        .filter(|file| roots.iter().any(|root| file.starts_with(root)));
    for file in modules.chain(setups) {
        let Some(dir) = file.parent() else { continue };
        let path = super::mapper::slash_path(file);
        let Some((index, (_, Some(babel)))) = rules
            .iter()
            .enumerate()
            .find(|(_, (pattern, _))| pattern.find(&path).is_some())
        else {
            continue;
        };
        if ignores.iter().any(|r| r.find(&path).is_some()) {
            continue;
        }
        let inputs = cache.entry((index, dir)).or_insert_with(|| {
            let mut inputs =
                no_mistakes_testing_engine::vitest_project_merge::TransformInputs::default();
            if !babel.babel.is_empty() {
                let mut paths = Vec::new();
                for config in &babel.babel {
                    paths.extend(config.inputs(ctx, dir, &mut inputs, &mut configs));
                }
                inputs.files = files::expand(ctx, paths, &mut configs)
                    .iter()
                    .map(|p| relative_slash_path(ctx.root, p))
                    .collect();
            }
            if let Some(module) = &babel.module {
                inputs.files.push(relative_slash_path(ctx.root, module));
            }
            std::sync::Arc::new(inputs)
        });
        project
            .jest
            .get_or_insert_default()
            .transform_inputs
            .insert(file.clone(), inputs.clone());
    }
}

fn preset_path(ctx: &MaterializeContext<'_>, root: &Path, name: &str) -> Option<PathBuf> {
    let from = no_mistakes_invocation::RepoPath::resolve_os_path(root, "jest.config.js");
    if name.starts_with('.') || Path::new(name).is_absolute() {
        ctx.resolver.resolve(name, &from)
    } else {
        ctx.resolver
            .resolve(&format!("{name}/jest-preset"), &from)
            .or_else(|| {
                ["js", "json", "cjs", "mjs"].iter().find_map(|ext| {
                    root.ancestors()
                        .take_while(|d| d.starts_with(ctx.root))
                        .map(|d| {
                            d.join("node_modules")
                                .join(name)
                                .join(format!("jest-preset.{ext}"))
                        })
                        .find(|p| p.is_file())
                })
            })
    }
}

fn preset(ctx: &MaterializeContext<'_>, path: &Path, name: &str) -> Option<Transforms> {
    let source = read_request_source(path).ok()?;
    let parsed = if path.extension()? == "json" {
        super::json::parse_json_options(path, &source).ok()?
    } else {
        use crate::integration_tests::{project_config::ConfigProjectInput, types::Framework};
        let input = ConfigProjectInput {
            root: ctx.root,
            framework: Framework::Jest,
            raw: name,
            path,
            source: &source,
            config_dir: path.parent()?,
            resolver: ctx.resolver,
        };
        with_program(path, &source, |program, source| {
            // This read supplies transform options only. A dynamic matcher in
            // the preset must not introduce a project-discovery fallback.
            crate::integration_tests::runner_config::without_jest_gaps(|| {
                super::ast::parse_program_options(program, source, path, &input)
            })
        })
        .ok()?
        .ok()?
    };
    let mut transforms = parsed.transforms;
    transforms.unknown |= parsed.partly_read;
    Some(transforms)
}
