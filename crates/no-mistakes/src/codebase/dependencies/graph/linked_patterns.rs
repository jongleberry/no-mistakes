use super::LinkedInputs;
use crate::fx::FxHashSet;
use no_mistakes_invocation::RepoPath;
use regex_automata::dfa::{dense, Automaton, StartKind};
use regex_automata::util::primitives::StateID;
use regex_automata::{Anchored, Input, MatchKind};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Expand each reachable (directory, matcher state tuple) once.
/// States include exclusions, so two ways into a folder coalesce only when
/// every expression agrees on which suffixes can match. Repeating a link is
/// useful for back/back/*, while a globstar at the same directory cannot grow
/// the queue forever.
pub(crate) struct LinkedPatterns<'a> {
    links: &'a LinkedInputs,
    prefixes: Vec<(&'a Path, PathBuf)>,
}

impl<'a> LinkedPatterns<'a> {
    pub(crate) fn new(
        links: &'a LinkedInputs,
        base: &Path,
        absolute: bool,
        expressions: &[String],
    ) -> anyhow::Result<Self> {
        Self::with_positive(links, base, absolute, expressions, |_| true)
    }

    pub(super) fn with_positive(
        links: &'a LinkedInputs,
        base: &Path,
        absolute: bool,
        expressions: &[String],
        positive: impl Fn(usize) -> bool,
    ) -> anyhow::Result<Self> {
        let mut result = Self {
            links,
            prefixes: Vec::new(),
        };
        if expressions.is_empty() || links.directory_links.is_empty() {
            return Ok(result);
        }
        let mut directories: Vec<_> = links
            .links
            .iter()
            .filter(|(link, _)| links.directory_links.contains(*link))
            .collect();
        directories.sort_unstable();
        // Build one DFA per expression so independent **/<name>/** patterns
        // never multiply into one oversized automaton, then walk their state
        // tuple together so exclusions distinguish links to the same target.
        let mut dfas = Vec::with_capacity(expressions.len());
        for expression in expressions {
            dfas.push(
                dense::Builder::new()
                    .configure(
                        dense::Config::new()
                            .start_kind(StartKind::Anchored)
                            .match_kind(MatchKind::All)
                            .dfa_size_limit(Some(8 * 1024 * 1024)),
                    )
                    .syntax(regex_automata::util::syntax::Config::new().utf8(false))
                    .build(expression)?,
            );
        }
        let advance = |dfa: &dense::DFA<Vec<u32>>, state: StateID, dir: &Path| {
            if dfa.is_dead_state(state) {
                return state;
            }
            let directory = RepoPath::slash_portable_display(dir)
                .bytes()
                .fold(state, |current, byte| dfa.next_state(current, byte));
            dfa.next_state(directory, b'/')
        };
        let mut initial = Vec::with_capacity(dfas.len());
        for dfa in &dfas {
            let start = dfa.start_state_forward(&Input::new(b"").anchored(Anchored::Yes))?;
            initial.push(if absolute {
                advance(dfa, start, base)
            } else {
                start
            });
        }
        let mut pending = VecDeque::from([(base, base.to_path_buf(), initial.into_boxed_slice())]);
        let mut seen = FxHashSet::default();
        while let Some((directory, prefix, states)) = pending.pop_front() {
            for &(link, target) in &directories {
                let Ok(rest) = link.strip_prefix(directory) else {
                    continue;
                };
                let next: Box<[StateID]> = dfas
                    .iter()
                    .zip(states.iter())
                    .map(|(dfa, &state)| advance(dfa, state, rest))
                    .collect();
                if dfas
                    .iter()
                    .zip(next.iter())
                    .enumerate()
                    .all(|(i, (dfa, &state))| !positive(i) || dfa.is_dead_state(state))
                {
                    continue;
                }
                let alias = prefix.join(rest);
                let has_hidden = alias
                    .strip_prefix(&links.root)
                    .unwrap_or(&alias)
                    .components()
                    .any(|c| c.as_os_str().to_str().is_some_and(|s| s.starts_with('.')));
                if links.project(&alias).as_ref() == Some(target) {
                    // The final dot-segment check can distinguish aliases that
                    // reach the same DFA state. Bound traversal, not candidates.
                    if seen.insert((target.as_path(), has_hidden, next.clone())) {
                        pending.push_back((target.as_path(), alias.clone(), next));
                    }
                    result.prefixes.push((target.as_path(), alias));
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.links.root
    }

    pub(crate) fn prefixes(&self) -> &[(&'a Path, PathBuf)] {
        &self.prefixes
    }

    pub(crate) fn any(&self, path: &Path, accepts: impl Fn(&Path) -> bool) -> bool {
        self.prefixes.iter().any(|(target, prefix)| {
            let Ok(rest) = path.strip_prefix(target) else {
                return false;
            };
            let alias = prefix.join(rest);
            accepts(&alias) && self.links.project_targets(&alias).iter().any(|t| t == path)
        })
    }
}

#[cfg(test)]
#[path = "linked_patterns_tests.rs"]
mod tests;

impl LinkedInputs {
    pub(crate) fn descendant_targets(&self, path: &Path) -> Vec<PathBuf> {
        if self.links.contains_key(path) {
            return Vec::new();
        }
        self.project_targets(path)
    }

    pub(crate) fn directory_aliases(&self, path: &Path) -> Vec<PathBuf> {
        let mut directories: Vec<_> = self
            .links
            .iter()
            .filter(|(link, _)| self.directory_links.contains(*link))
            .collect();
        directories.sort_unstable();
        let classifier_segment = |below: &Path| {
            below.components().find_map(|part| match part.as_os_str().to_str() {
                Some("testdata") => Some("testdata"),
                Some("fixtures") => Some("fixtures"),
                Some("test-cases") => Some("test-cases"),
                Some("src") => Some("src"),
                _ => None,
            })
        };
        let mut queue = VecDeque::from([path.to_path_buf()]);
        let mut visited = FxHashSet::default();
        let mut aliases = Vec::new();
        while let Some(current) = queue.pop_front() {
            for &(link, target) in &directories {
                let Ok(rest) = current.strip_prefix(target) else {
                    continue;
                };
                let alias = link.join(rest);
                if crate::codebase::ts_source::is_under_configured_skip_directories(
                    &self.root, &alias, &self.skip,
                ) {
                    continue;
                }
                if !self.project_targets(&alias).iter().any(|t| t == path) {
                    continue;
                }
                let state = (link.as_path(), classifier_segment(rest));
                if visited.insert(state) {
                    aliases.push(alias.clone());
                    queue.push_back(alias);
                }
            }
        }
        aliases.sort();
        aliases.dedup();
        aliases
    }
}
