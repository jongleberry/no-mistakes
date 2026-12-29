use super::{
    globs::{compile_patterns, selected_by},
    CoverageUnit, RULE_ID,
};
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(super) struct CoveragePath {
    pub(super) rel: String,
    pub(super) synthetic: bool,
}

pub(super) fn coverage_paths(
    root: &Path,
    unit: &CoverageUnit,
    files: &[PathBuf],
) -> Result<(Vec<CoveragePath>, Vec<String>)> {
    let selected = input_filter(unit)
        .with_context(|| format!("invalid glob in {RULE_ID} {}", unit.project))?;
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();

    for rel in files.iter().map(|path| relative_slash_path(root, path)) {
        if selected(&rel) && seen.insert(rel.clone()) {
            paths.push(CoveragePath {
                rel,
                synthetic: false,
            });
        }
    }

    let mut unknown = Vec::new();
    let mut witnesses = BTreeSet::new();
    if unit.source == super::CoverageSource::TestInclude {
        use no_mistakes_rule_kernel::workspace_glob::{grouped_witness, split_workspace_pattern};
        for raw in &unit.patterns {
            let (negative, pattern) = split_workspace_pattern(raw);
            if negative || !needs_recursive_witness(&pattern) {
                continue;
            }
            if pattern.contains('(') {
                let rel = grouped_witness(&pattern)?;
                if !selected(&rel) {
                    unknown.push(pattern);
                    continue;
                }
                witnesses.insert(rel);
            } else {
                witnesses.insert(witness_path(&pattern));
            }
        }
    } else {
        witnesses.extend(witness_paths(&unit.patterns));
    }
    for rel in witnesses {
        if selected(&rel) && seen.insert(rel.clone()) {
            paths.push(CoveragePath {
                rel,
                synthetic: true,
            });
        }
    }

    Ok((paths, unknown))
}

type InputFilter = Box<dyn Fn(&str) -> bool>;

fn input_filter(unit: &CoverageUnit) -> Result<InputFilter> {
    if unit.source == super::CoverageSource::TestInclude {
        use no_mistakes_rule_kernel::workspace_glob::{split_workspace_pattern, VitestGlobSet};
        let mut include = Vec::new();
        let mut exclude = Vec::new();
        for raw in &unit.patterns {
            let (negative, pattern) = split_workspace_pattern(raw);
            if negative {
                exclude.push(pattern);
            } else {
                include.push(pattern);
            }
        }
        let include = VitestGlobSet::build(&include)?;
        let exclude = VitestGlobSet::build(&exclude)?;
        return Ok(Box::new(move |path| {
            include.is_match(path) && !exclude.is_match(path)
        }));
    }
    let compiled = compile_patterns(&unit.patterns)?;
    Ok(Box::new(move |path| selected_by(&compiled, path)))
}

pub fn witness_paths(patterns: &[String]) -> Vec<String> {
    patterns
        .iter()
        .filter(|pattern| !pattern.starts_with('!'))
        .filter(|pattern| needs_recursive_witness(pattern))
        .map(|pattern| witness_path(pattern))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn needs_recursive_witness(pattern: &str) -> bool {
    let chars = pattern.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index + 1 < chars.len() {
        if chars[index] == '*' && chars[index + 1] == '*' {
            let next = chars.get(index + 2);
            if next.is_some_and(|ch| *ch != '/') {
                return true;
            }
            if next == Some(&'/') {
                let tail = chars[index + 3..].iter().collect::<String>();
                return tail.chars().any(|ch| ch != '*' && ch != '/');
            }
        }
        index += 1;
    }
    false
}

pub fn witness_path(pattern: &str) -> String {
    let mut chars = pattern.chars().peekable();
    let mut out = String::with_capacity(pattern.len() + 24);
    while let Some(ch) = chars.next() {
        match ch {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                out.push_str("__no_mistakes_witness__/nested");
            }
            '*' => out.push_str("__no_mistakes_witness__"),
            '?' => out.push('x'),
            '{' => copy_first_brace_alternative(&mut chars, &mut out),
            '[' => copy_first_class_character(&mut chars, &mut out),
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            ch => out.push(ch),
        }
    }
    out.trim_matches('/').to_string()
}

fn copy_first_brace_alternative<I>(chars: &mut std::iter::Peekable<I>, out: &mut String)
where
    I: Iterator<Item = char>,
{
    for ch in chars.by_ref() {
        match ch {
            ',' => {
                for rest in chars.by_ref() {
                    if rest == '}' {
                        break;
                    }
                }
                break;
            }
            '}' => break,
            ch => out.push(ch),
        }
    }
}

fn copy_first_class_character<I>(chars: &mut std::iter::Peekable<I>, out: &mut String)
where
    I: Iterator<Item = char>,
{
    let first = chars.next().unwrap_or('x');
    out.push(first);
    for ch in chars.by_ref() {
        if ch == ']' {
            break;
        }
    }
}
