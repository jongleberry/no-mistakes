mod helpers;
mod messages;
mod scopes;
pub use helpers::source_candidates;
use helpers::{check_source_to_test, duplicate_group_base, stem_and_dir};
use messages::missing_source_message;
pub use scopes::scope_findings;
use scopes::{in_scopes, normalized_scopes, normalized_tests_dir};

use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub use no_mistakes_testing_engine::ids::VITEST_TEST_CORRESPONDENCE as RULE_ID;

const DEFAULT_TEST_EXTENSIONS: &[&str] = &[".test.mts", ".test.ts", ".test.tsx"];
const DEFAULT_TESTS_DIR: &str = "__tests__";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub scopes: Vec<String>,
    pub test_extensions: Vec<String>,
    pub tests_dir: String,
    pub direction: Direction,
    pub stem_suffixes_to_strip: Vec<String>,
    pub duplicate_stem_group: DuplicateStemGroup,
}

#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    #[default]
    Both,
    TestToSource,
    SourceToTest,
}

#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DuplicateStemGroup {
    #[default]
    Exact,
    FirstDotSegment,
}

impl Direction {
    fn checks_test_to_source(self) -> bool {
        matches!(self, Self::Both | Self::TestToSource)
    }

    fn checks_source_to_test(self) -> bool {
        matches!(self, Self::Both | Self::SourceToTest)
    }
}

pub fn scan(root: &Path, opts: &Options, files: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    let exts: Vec<&str> = if opts.test_extensions.is_empty() {
        DEFAULT_TEST_EXTENSIONS.to_vec()
    } else {
        opts.test_extensions.iter().map(String::as_str).collect()
    };
    let tdir = normalized_tests_dir(&opts.tests_dir);
    let sep = format!("/{tdir}/");
    let pre = format!("{tdir}/");

    let scopes = normalized_scopes(&opts.scopes);
    let rel_set: HashSet<String> = files.iter().map(|p| relative_slash_path(root, p)).collect();
    let test_files: Vec<(String, &str)> = files
        .iter()
        .filter_map(|p| {
            let rel = relative_slash_path(root, p);
            if !in_scopes(&rel, scopes.as_deref()) {
                return None;
            }
            exts.iter().find(|&&e| rel.ends_with(e)).map(|&e| (rel, e))
        })
        .collect();

    let mut findings = Vec::new();
    let mut dir_stems: HashMap<String, Vec<String>> = HashMap::new();

    if opts.direction.checks_test_to_source() {
        for (rel, test_ext) in &test_files {
            if rel.contains(sep.as_str()) || rel.starts_with(pre.as_str()) {
                continue;
            }
            let (dir, base) = stem_and_dir(rel, test_ext);
            dir_stems
                .entry(dir.clone())
                .or_default()
                .push(duplicate_group_base(&base, opts.duplicate_stem_group));
            let mut candidates = source_candidates(&dir, &base, test_ext);
            for suffix in &opts.stem_suffixes_to_strip {
                if let Some(stripped) = base.strip_suffix(suffix.as_str()) {
                    if !stripped.is_empty() {
                        candidates.extend(source_candidates(&dir, stripped, test_ext));
                    }
                }
            }
            if !candidates.iter().any(|c| rel_set.contains(c.as_str())) {
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.clone(),
                    line: 1,
                    message: missing_source_message(rel, &base, &opts.stem_suffixes_to_strip),
                    import: None,
                    target: None,
                });
            }
        }

        if opts.direction == Direction::Both {
            for (dir, stems) in &dir_stems {
                let mut seen = HashSet::new();
                let dups: HashSet<&str> = stems
                    .iter()
                    .filter(|s| !seen.insert(s.as_str()))
                    .map(String::as_str)
                    .collect();
                for dup in dups {
                    for (rel, test_ext) in &test_files {
                        let (fdir, fbase) = stem_and_dir(rel, test_ext);
                        if !rel.contains(sep.as_str())
                            && !rel.starts_with(pre.as_str())
                            && fdir == *dir
                            && duplicate_group_base(&fbase, opts.duplicate_stem_group) == dup
                        {
                            findings.push(RuleFinding {
                                causes: Vec::new(),
                                uncovered_lines: Vec::new(),
                                rule: RULE_ID.to_string(),
                                file: rel.clone(),
                                line: 1,
                                message: format!(
                                    "{rel}: duplicate-stem test files must live under {tdir}/"
                                ),
                                import: None,
                                target: None,
                            });
                        }
                    }
                }
            }
        }
    }

    if opts.direction.checks_source_to_test() {
        findings.extend(check_source_to_test(
            files,
            root,
            opts,
            scopes.as_deref(),
            &exts,
            &rel_set,
            &tdir,
        ));
    }
    findings.sort_by(|a, b| a.file.cmp(&b.file).then(a.message.cmp(&b.message)));
    Ok(findings)
}

#[cfg(test)]
mod tests;
