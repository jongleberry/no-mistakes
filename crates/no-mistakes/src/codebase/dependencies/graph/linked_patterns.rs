use super::LinkedInputs;
use no_mistakes_invocation::RepoPath;
use regex_automata::dfa::{dense, Automaton, StartKind};
use regex_automata::{Anchored, Input, MatchKind};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// One representative prefix per reachable (directory, matcher state).
/// States include exclusions, so two ways into a folder coalesce only when
/// the same suffixes can match. Repeating a link is useful for back/back/*
/// but a globstar at the same directory cannot grow the queue forever.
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
        let mut result = Self {
            links,
            prefixes: Vec::new(),
        };
        if expressions.is_empty() || links.directory_links.is_empty() {
            return Ok(result);
        }
        // globset compiles byte regexes. Keep all matching alternatives alive
        // for ordered triggers, and use the original matcher for final selection.
        let dfa = dense::Builder::new()
            .configure(
                dense::Config::new()
                    .start_kind(StartKind::Anchored)
                    .match_kind(MatchKind::All)
                    .dfa_size_limit(Some(8 * 1024 * 1024)),
            )
            .syntax(regex_automata::util::syntax::Config::new().utf8(false))
            .build_many(expressions)?;
        let initial = dfa.start_state_forward(&Input::new(b"").anchored(Anchored::Yes))?;
        let advance = |state, dir: &Path| {
            let directory = RepoPath::slash_portable_display(dir)
                .bytes()
                .fold(state, |current, byte| dfa.next_state(current, byte));
            dfa.next_state(directory, b'/')
        };
        let initial = if absolute {
            advance(initial, base)
        } else {
            initial
        };
        let mut pending = VecDeque::from([(base, base.to_path_buf(), initial)]);
        let mut seen = HashSet::new();
        let mut directories: Vec<_> = links
            .links
            .iter()
            .filter(|(link, _)| links.directory_links.contains(*link))
            .collect();
        directories.sort_unstable();
        while let Some((directory, prefix, state)) = pending.pop_front() {
            for &(link, target) in &directories {
                let Ok(rest) = link.strip_prefix(directory) else {
                    continue;
                };
                let next = advance(state, rest);
                if dfa.is_dead_state(next) || seen.contains(&(target, next)) {
                    continue;
                }
                let alias = prefix.join(rest);
                if links.project(&alias).as_ref() == Some(target) {
                    seen.insert((target, next));
                    pending.push_back((target, alias.clone(), next));
                    result.prefixes.push((target, alias));
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.links.root
    }

    pub(crate) fn any(&self, path: &Path, accepts: impl Fn(&Path) -> bool) -> bool {
        self.prefixes.iter().any(|(target, prefix)| {
            let Ok(rest) = path.strip_prefix(target) else {
                return false;
            };
            let alias = prefix.join(rest);
            accepts(&alias) && self.links.project(&alias).as_deref() == Some(path)
        })
    }
}
