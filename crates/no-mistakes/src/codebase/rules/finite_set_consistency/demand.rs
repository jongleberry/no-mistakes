use super::{extract, Options, RULE_ID, TS_CALL_FIRST_STRING_ARGUMENT};
use crate::codebase::ts_source::facts::literal_sets::Target;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Request boundaries use this before collection so the finite-set rule can
/// borrow the shared fact map instead of parsing its configured files itself.
#[doc(hidden)]
pub fn required_call_site_fact_files(root: &Path, config: &NoMistakesConfig) -> Vec<PathBuf> {
    try_required_call_site_fact_files(root, config).unwrap_or_default()
}

/// Fallible counterpart used by request boundaries that must surface malformed
/// rule options as configuration errors.
pub fn try_required_call_site_fact_files(
    root: &Path,
    config: &NoMistakesConfig,
) -> Result<Vec<PathBuf>> {
    collect(root, config, extract::resolve_spec_files, None)
}

pub(crate) fn call_site_fact_files_from_inventory(
    root: &Path,
    config: &NoMistakesConfig,
    inventory: &crate::codebase::ts_source::FileInventory,
) -> Result<Vec<PathBuf>> {
    collect(
        root,
        config,
        |root, file, target_roots| {
            let present = |path: &Path| {
                inventory
                    .classification_for_path(path)
                    .is_some_and(|kind| kind.target_is_file())
            };
            let repo_path = crate::config::resolve(root, Path::new(file));
            if present(&repo_path) {
                return vec![repo_path];
            }
            let paths = target_roots
                .iter()
                .filter(|target| target.as_path() != root)
                .map(|target| crate::config::resolve(target, Path::new(file)))
                .filter(|path| present(path))
                .collect::<Vec<_>>();
            if paths.is_empty() {
                vec![repo_path]
            } else {
                paths
            }
        },
        None,
    )
}

fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    resolve: impl Fn(&Path, &str, &[PathBuf]) -> Vec<PathBuf>,
    mut context: Option<&mut crate::codebase::ts_source::facts::TsFactContext>,
) -> Result<Vec<PathBuf>> {
    let resolve = &resolve;
    let paths: Result<Vec<Vec<PathBuf>>> = config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            opts.validate()?;
            if config.effective_rule_analysis(rule)?.effort == crate::config::v2::Effort::Low {
                return Ok(Vec::new());
            }
            let target_roots = super::super::target_roots(root, config, rule);
            let mut files = Vec::new();
            for spec in opts.sets {
                let key = spec.literal_key();
                if key.is_none() && spec.kind != TS_CALL_FIRST_STRING_ARGUMENT {
                    continue;
                }
                for path in resolve(root, &spec.file, &target_roots) {
                    if let (Some(ctx), Some(key)) = (context.as_deref_mut(), &key) {
                        std::sync::Arc::make_mut(&mut ctx.literal_targets)
                            .entry(path.clone())
                            .or_default()
                            .insert(key.clone());
                    }
                    files.push(path);
                }
            }
            Ok(files)
        })
        .collect();
    let mut paths = paths?.into_iter().flatten().collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

impl super::SetSpec {
    pub(super) fn literal_key(&self) -> Option<Target> {
        match self.kind.as_str() {
            "ts-literal-union" => Some(Target::Alias(self.target.clone())),
            "ts-const-object-values" => Some(Target::Object(self.target.clone())),
            _ => None,
        }
    }
}

pub fn configure_sources(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut crate::codebase::check_facts::CheckFactPlan,
) -> Result<Vec<PathBuf>> {
    collect(
        root,
        config,
        extract::resolve_spec_files,
        Some(&mut plan.graph_context),
    )
}
