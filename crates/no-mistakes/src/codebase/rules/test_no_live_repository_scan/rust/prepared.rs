use super::{
    relative_slash_path, Language, NoMistakesConfig, Options, Path, PathBuf, Result, RuleFinding,
    SourceStore, RULE_ID,
};
use crate::codebase::rules::{path_filter, selected_files};
use crate::fx::FxHashMap;
use std::sync::{Arc, OnceLock};

type Output = (Vec<RuleFinding>, Vec<RuleFinding>);
struct Projection {
    options: Arc<Options>,
    key: Arc<crate::config::v2::schema::RuleOptions>,
    result: OnceLock<Output>,
}

#[derive(Default)]
pub(crate) struct RustScans {
    root: PathBuf,
    files: FxHashMap<PathBuf, Vec<Projection>>,
}

fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    application: &crate::config::v2::schema::RuleDef,
    all_files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let (scope, _) =
        selected_files::rule_scope_files_with_roots(root, config, application, all_files);
    let rs_files: Vec<_> = path_filter::filter_rule_files(root, config, application, &scope)?
        .into_iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();

    Ok(rs_files)
}

// Register only paths selected by the rule. Graph workers never retain syn trees.
#[doc(hidden)]
pub fn prepare_rust_scans(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<()> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut plan = RustScans {
        root,
        ..Default::default()
    };
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        if options.language != Language::Rust {
            continue;
        }
        options.validate()?;
        let options = Arc::new(options);
        let key = Arc::new(application.options.clone());
        for path in selected(&plan.root, config, application, files)? {
            plan.files.entry(path).or_default().push(Projection {
                options: options.clone(),
                key: key.clone(),
                result: OnceLock::new(),
            });
        }
    }
    let _ = sources.rust_scans.set(plan);
    Ok(())
}

impl RustScans {
    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub(crate) fn project(
        &self,
        file: &Path,
        syntax: std::result::Result<&syn::File, &syn::Error>,
    ) {
        if let Some(projections) = self.files.get(file) {
            for projection in projections {
                projection.result.get_or_init(|| {
                    (crate::codebase::rules::rule_set::testing()
                        .test_no_live_repository_scan
                        .scan_rust_parsed)(
                        relative_slash_path(&self.root, file),
                        syntax,
                        &projection.options,
                    )
                });
            }
        }
    }

    pub(crate) fn output(
        &self,
        root: &Path,
        file: &Path,
        key: &crate::config::v2::schema::RuleOptions,
    ) -> Option<Output> {
        if root != self.root {
            return None;
        }
        self.files
            .get(file)?
            .iter()
            .find(|p| p.key.as_ref() == key)?
            .result
            .get()
            .cloned()
    }
}
