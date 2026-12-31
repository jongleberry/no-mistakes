//! Nx's `findMatchingProjects`: the projects a list of names, tags, directories and globs picks.

use super::nx_projects::NxNode;
use super::syntax::nx_spellings;
use globset::GlobBuilder;
use regex::Regex;
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub(super) struct Matched {
    pub(super) projects: BTreeSet<usize>,
    /// Inclusions that pick no project.
    pub(super) unmatched: Vec<String>,
    /// Patterns that cannot be evaluated; an exclusion among them removed nothing.
    pub(super) unreadable: Vec<String>,
    /// Patterns that may also match a project that cannot be read, with that project's file.
    pub(super) incomplete: Vec<(String, String)>,
}

#[derive(Clone, Copy)]
enum Label {
    Name,
    Tag,
    Directory,
    Unlabeled,
}

/// Patterns apply in order. `partial_names` is Nx's rule for `implicitDependencies`, where a
/// plain `ui` also names `@scope/ui`; task inputs match names exactly.
pub(super) fn matching(nodes: &[NxNode], patterns: &[&str], partial_names: bool) -> Matched {
    let mut out = Matched::default();
    for &pattern in patterns.iter().filter(|pattern| !pattern.is_empty()) {
        let (exclude, body) = pattern
            .strip_prefix('!')
            .map_or((false, pattern), |body| (true, body));
        let (label, value) = labelled(nodes, body);
        let Some(hits) = hits(nodes, label, value, partial_names) else {
            out.unreadable.push(pattern.to_string());
            continue;
        };
        if let Some(file) = blind_spot(nodes, label, value) {
            out.incomplete.push((pattern.to_string(), file.to_string()));
        }
        if exclude {
            out.projects.retain(|index| !hits.contains(index));
        } else if hits.is_empty() {
            out.unmatched.push(pattern.to_string());
        } else {
            out.projects.extend(hits);
        }
    }
    out
}

fn labelled<'a>(nodes: &[NxNode], body: &'a str) -> (Label, &'a str) {
    if nodes.iter().any(|node| node.name == body) {
        return (Label::Name, body);
    }
    match body.split_once(':') {
        Some(("name", value)) => (Label::Name, value),
        Some(("tag", value)) => (Label::Tag, value),
        Some(("directory", value)) => (Label::Directory, value),
        Some(("unlabeled", value)) => (Label::Unlabeled, value),
        _ => (Label::Unlabeled, body),
    }
}

/// A project the pattern cannot be judged against. An exact name or directory that is found is
/// proven, since Nx allows neither twice.
fn blind_spot<'a>(nodes: &'a [NxNode], label: Label, value: &str) -> Option<&'a str> {
    if value == "*" {
        return None;
    }
    let exact = !value.contains(['*', '?', '|', '{', '}', '(', ')', '[', '\\']);
    let named = |node: &NxNode| !node.name_unknown && node.name == value;
    let rooted = |node: &NxNode| !node.root_unknown && node.root == value;
    let proven = exact
        && nodes.iter().any(|node| match label {
            Label::Name => named(node),
            Label::Directory => rooted(node),
            Label::Unlabeled => named(node) || rooted(node),
            Label::Tag => false,
        });
    if proven {
        return None;
    }
    nodes
        .iter()
        .find(|node| match label {
            Label::Name => node.name_unknown,
            Label::Directory => node.root_unknown,
            Label::Unlabeled => node.name_unknown || node.root_unknown,
            Label::Tag => node.tags_unknown,
        })
        .map(|node| node.file.as_str())
}

fn hits(
    nodes: &[NxNode],
    label: Label,
    value: &str,
    partial_names: bool,
) -> Option<BTreeSet<usize>> {
    if value == "*" {
        return Some((0..nodes.len()).collect());
    }
    let select = |test: &dyn Fn(&NxNode) -> bool| {
        (0..nodes.len())
            .filter(|&index| test(&nodes[index]))
            .collect::<BTreeSet<_>>()
    };
    let glob = text_matcher(value)?;
    let by_name = || {
        let exact = select(&|node| node.name == value);
        if !exact.is_empty() {
            return exact;
        }
        if partial_names && !value.contains(['*', '|', '{', '}', '(', ')', '[']) {
            let word = whole_word(value);
            return select(&|node| word.is_match(&node.name));
        }
        select(&|node| glob(&node.name))
    };
    // Nx's root project has the root `.`.
    let by_directory = || {
        select(&|node| {
            glob(if node.root.is_empty() {
                "."
            } else {
                &node.root
            })
        })
    };
    Some(match label {
        Label::Name => by_name(),
        Label::Tag => select(&|node| node.tags.iter().any(|tag| glob(tag))),
        Label::Directory => by_directory(),
        Label::Unlabeled => Some(by_name())
            .filter(|found| !found.is_empty())
            .unwrap_or_else(by_directory),
    })
}

/// `None` is a glob that is not evaluated.
fn text_matcher(value: &str) -> Option<impl Fn(&str) -> bool + '_> {
    let globs = nx_spellings(value, false)
        .ok()?
        .iter()
        .map(|spelling| {
            GlobBuilder::new(spelling)
                .literal_separator(true)
                .backslash_escape(true)
                .empty_alternates(true)
                .build()
                .map(|glob| glob.compile_matcher())
        })
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some(move |text: &str| text == value || globs.iter().any(|glob| glob.is_match(text)))
}

fn whole_word(value: &str) -> Regex {
    let pattern = format!(
        "(?i)(^|[^@a-zA-Z0-9-]){}($|[^@a-zA-Z0-9-])",
        regex::escape(value)
    );
    Regex::new(&pattern).expect("escaped text is a valid regex")
}
