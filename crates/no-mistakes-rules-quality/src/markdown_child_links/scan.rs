use super::{matches_group, relative, CompiledGroup, RULE_ID};
use crate::markdown_facts::MarkdownFactMap;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_analysis::path_remapper::FrozenPathRemapper;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn scan(
    root: &Path,
    files: &[PathBuf],
    facts: &MarkdownFactMap,
    groups: &[CompiledGroup],
) -> Result<Vec<RuleFinding>> {
    let known = files.iter().cloned().collect::<BTreeSet<_>>();
    let remapper = FrozenPathRemapper::from_paths(files.iter().cloned());
    let mut findings = Vec::new();
    for group in groups {
        findings.extend(scan_group(root, files, facts, group, &known, &remapper)?);
    }
    Ok(findings)
}

fn scan_group(
    root: &Path,
    files: &[PathBuf],
    facts: &MarkdownFactMap,
    group: &CompiledGroup,
    known: &BTreeSet<PathBuf>,
    remapper: &FrozenPathRemapper,
) -> Result<Vec<RuleFinding>> {
    let parents: Vec<&PathBuf> = files
        .iter()
        .filter(|path| matches_group(&group.parents, &relative(root, path)))
        .collect();
    let indexes = folder_indexes(&parents);
    let mut linked = BTreeSet::new();
    for parent in &parents {
        let facts = facts.get_for_rule(parent, RULE_ID)?;
        let mut destinations = facts.link_destinations.clone();
        if group.count_canonical_html_list_items {
            destinations.extend(super::links::canonical_html_destinations(&facts.source));
        }
        for link in super::links::resolve_parent_links(root, parent, &destinations, known, remapper)
        {
            if group.require_whole_file && !link.whole_file {
                continue;
            }
            // A parent does not reach itself by linking to its own sections.
            let targets = indexes.get(link.path.as_path());
            let targets = targets.map_or_else(|| vec![link.path.clone()], Clone::clone);
            linked.extend(targets.into_iter().filter(|target| target != *parent));
        }
    }
    files
        .iter()
        .filter(|path| matches_group(&group.children, &relative(root, path)))
        .filter(|child| !linked.contains(*child))
        .filter(|child| !parents.contains(child) || has_parent_above(child, &parents))
        .map(|child| {
            let source = &facts.get_for_rule(child, RULE_ID)?.source;
            Ok(missing_link(root, child, group.require_whole_file, source))
        })
        .collect::<Result<Vec<_>>>()
}

/// The page that a link to a folder opens. That is the folder's only configured
/// parent, or the ones named `README` or `index` when it has several.
fn folder_indexes<'a>(parents: &[&'a PathBuf]) -> BTreeMap<&'a Path, Vec<PathBuf>> {
    let mut folders: BTreeMap<&Path, Vec<PathBuf>> = BTreeMap::new();
    for parent in parents {
        if let Some(folder) = parent.parent() {
            folders
                .entry(folder)
                .or_default()
                .push(parent.to_path_buf());
        }
    }
    for pages in folders.values_mut().filter(|pages| pages.len() > 1) {
        pages.retain(|page| {
            let name = page.file_stem().unwrap_or_default();
            name.eq_ignore_ascii_case("readme") || name.eq_ignore_ascii_case("index")
        });
    }
    folders
}

/// No configured parent sits above the topmost parent, so none can be asked to
/// link to it. Two parents in one folder are both topmost.
fn has_parent_above(child: &Path, parents: &[&PathBuf]) -> bool {
    let folder = child.parent().unwrap_or(child);
    parents.iter().any(|parent| {
        parent
            .parent()
            .is_some_and(|above| above != folder && folder.starts_with(above))
    })
}

fn missing_link(root: &Path, child: &Path, require_whole_file: bool, source: &str) -> RuleFinding {
    let file = relative(root, child);
    let kind = if require_whole_file {
        "whole-file markdown link"
    } else {
        "markdown link"
    };
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.clone(),
        line: first_content_line(source),
        message: format!(
            "{file} is not linked from a configured parent markdown file; add a {kind} to this file from a parent"
        ),
        import: None,
        target: Some(file), uncovered_lines: Vec::new()
    }
}

fn first_content_line(source: &str) -> usize {
    let mut in_comment = false;
    for (index, line) in source.lines().enumerate() {
        let mut text = line.trim_start_matches('\u{feff}').trim();
        loop {
            if in_comment {
                let Some((_, tail)) = text.split_once("-->") else {
                    break;
                };
                text = tail.trim();
                in_comment = false;
            } else if let Some(tail) = text.strip_prefix("<!--") {
                text = tail;
                in_comment = true;
            } else {
                if !text.is_empty() {
                    return index + 1;
                }
                break;
            }
        }
    }
    1
}
