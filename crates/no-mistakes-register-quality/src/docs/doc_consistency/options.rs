use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct SubstringSpec {
    pub(crate) file: String,
    pub(crate) substring: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct BannedPattern {
    pub(crate) files: Vec<String>,
    pub(crate) pattern: String,
    pub(crate) message: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) required_files: Vec<String>,
    pub(crate) required_heading: Option<String>,
    pub(crate) required_substrings: Vec<SubstringSpec>,
    pub(crate) banned_substrings: Vec<String>,
    pub(crate) banned_patterns: Vec<BannedPattern>,
    /// The config file that holds these options, relative to the root.
    #[serde(skip)]
    pub(super) declared_in: Option<String>,
}

impl Options {
    pub(super) fn retain_selected_substrings(
        &mut self,
        root: &std::path::Path,
        config: &no_mistakes_core::config::v2::NoMistakesConfig,
        target_roots: &[std::path::PathBuf],
        filter: &no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    ) {
        let skip = no_mistakes_core::codebase::rules::skip_dir_set(config);
        self.required_substrings.retain(|spec| {
            let path = no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_core::config::resolve(root, std::path::Path::new(&spec.file)),
            );
            filter.is_match(&path)
                && no_mistakes_core::codebase::rules::file_allowed_by_roots_and_skip(
                    root,
                    &skip,
                    &path,
                    target_roots,
                )
        });
    }
}

pub(crate) fn validate_options(opts: &Options) -> anyhow::Result<()> {
    super::patterns::compile(&opts.banned_patterns)?;
    Ok(())
}
