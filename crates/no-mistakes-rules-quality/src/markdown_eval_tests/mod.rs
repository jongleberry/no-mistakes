use anyhow::Result;
use no_mistakes_rule_kernel::config_entries::{entry_indexes, ConfigEntries};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;

mod scan;
pub use scan::scan;

pub const RULE_ID: &str = "markdown-eval-tests";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub allow: Vec<String>,
}

pub struct CompiledOptions {
    include: GlobMatcher,
    allow: BTreeMap<String, usize>,
    markdown: Regex,
    shell: Regex,
    evals: Regex,
    pub config: ConfigEntries,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        include: GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?,
        allow: entry_indexes(&opts.allow),
        markdown: Regex::new(r#"['"`][^'"`]*\.md['"`]"#)?,
        shell: Regex::new(
            r#"\b(?:execFileSync|execSync|spawnSync|execFile|exec|spawn)\(\s*['"`](?:bash|sh|zsh|/bin/bash|/bin/sh)['"`]"#,
        )?,
        evals: Regex::new(r"\beval\b")?,
        config: ConfigEntries::default(),
    })
}

fn is_eval_test(source: &str, opts: &CompiledOptions) -> bool {
    opts.markdown.is_match(source) && opts.shell.is_match(source) && opts.evals.is_match(source)
}

impl CompiledOptions {
    pub fn includes(&self, path: &str) -> bool {
        self.include.is_match(path)
    }
}
