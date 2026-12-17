use anyhow::Result;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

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
    allow_indices: BTreeMap<String, Vec<usize>>,
    markdown: Regex,
    shell: Regex,
    evals: Regex,
    read_failed: AtomicBool,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let mut allow_indices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, entry) in opts.allow.iter().enumerate() {
        allow_indices.entry(entry.clone()).or_default().push(index);
    }
    Ok(CompiledOptions {
        include: GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?,
        allow_indices,
        markdown: Regex::new(r#"['"`][^'"`]*\.md['"`]"#)?,
        shell: Regex::new(
            r#"\b(?:execFileSync|execSync|spawnSync|execFile|exec|spawn)\(\s*['"`](?:bash|sh|zsh|/bin/bash|/bin/sh)['"`]"#,
        )?,
        evals: Regex::new(r"\beval\b")?,
        read_failed: AtomicBool::new(false),
    })
}

fn is_eval_test(source: &str, opts: &CompiledOptions) -> bool {
    opts.markdown.is_match(source) && opts.shell.is_match(source) && opts.evals.is_match(source)
}

impl CompiledOptions {
    pub fn includes(&self, path: &str) -> bool {
        self.include.is_match(path)
    }

    pub fn analysis_complete(&self) -> bool {
        !self.read_failed.load(std::sync::atomic::Ordering::Relaxed)
    }
}
