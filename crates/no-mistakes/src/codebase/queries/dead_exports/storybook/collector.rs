use super::{main_config, story_meta, StoryMeta};
use crate::codebase::queries::shared::Target;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::resolve_config_path;
use dashmap::DashMap;
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) struct StorybookCollector {
    configs: Vec<PathBuf>,
    config_set: BTreeSet<PathBuf>,
    target: PathBuf,
    root: PathBuf,
    main_stories: DashMap<PathBuf, (Vec<String>, bool)>,
    story_meta: OnceLock<StoryMeta>,
}

impl fmt::Debug for StorybookCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorybookCollector")
            .field("configs", &self.configs.len())
            .finish_non_exhaustive()
    }
}

impl StorybookCollector {
    pub(crate) fn for_target(target: &Target, config: &NoMistakesConfig) -> Option<Arc<Self>> {
        let configured = config.tests.storybook.configs.as_ref()?.values();
        if configured.is_empty() {
            return None;
        }
        let mut config_set = BTreeSet::new();
        let configs: Vec<PathBuf> = configured
            .iter()
            .map(|raw| resolve_config_path(&target.root, raw))
            .filter(|path| config_set.insert(path.clone()))
            .collect();
        Some(Arc::new(Self {
            configs,
            config_set,
            target: target.abs_file.clone(),
            root: target.root.clone(),
            main_stories: DashMap::new(),
            story_meta: OnceLock::new(),
        }))
    }

    pub(crate) fn configs(&self) -> &[PathBuf] {
        &self.configs
    }

    pub(crate) fn record(&self, path: &Path, source: &str, program: &Program<'_>) {
        if self.config_set.contains(path) {
            let dir = path.parent().unwrap_or(&self.root);
            let extracted = main_config::extract_stories(program, source, dir, &self.root);
            self.main_stories.insert(path.to_path_buf(), extracted);
        }
        if path == self.target {
            let _ = self.story_meta.set(story_meta::parse(program, source));
        }
    }

    pub(super) fn stories(&self, cfg: &Path) -> Option<(Vec<String>, bool)> {
        self.main_stories
            .get(cfg)
            .map(|entry| entry.value().clone())
    }

    pub(super) fn story_meta(&self) -> Option<&StoryMeta> {
        self.story_meta.get()
    }

    pub(super) fn config_stories(
        &self,
        target: &Target,
        facts: &crate::codebase::ts_source::facts::TsFactMap,
        cfg: &Path,
    ) -> Result<(Vec<String>, bool), (PathBuf, super::super::super::diagnostics::Reason, String)>
    {
        use super::super::super::diagnostics::Reason;
        if let Some(stories) = self.stories(cfg) {
            return Ok(stories);
        }
        if let Some(file_facts) = facts.get(cfg) {
            if let Some(error) = &file_facts.operational_error {
                return Err((
                    cfg.to_path_buf(),
                    Reason::OperationalError,
                    format!("configured Storybook config could not be read: {error}"),
                ));
            }
            if let Some(error) = &file_facts.parse_error {
                return Err((
                    cfg.to_path_buf(),
                    Reason::ParseError,
                    format!("configured Storybook config could not be parsed: {error}"),
                ));
            }
        }
        let cfg_source = target.sources.read_source_path(cfg).map_err(|err| {
            (
                cfg.to_path_buf(),
                Reason::OperationalError,
                format!("configured Storybook config could not be read: {err}"),
            )
        })?;
        let cfg_dir = cfg.parent().unwrap_or(&target.root);
        target
            .session
            .with_program(cfg, &cfg_source, |program, src| {
                main_config::extract_stories(program, src, cfg_dir, &target.root)
            })
            .map_err(|err| {
                (
                    cfg.to_path_buf(),
                    Reason::ParseError,
                    format!("configured Storybook config could not be parsed: {err}"),
                )
            })
    }
}
