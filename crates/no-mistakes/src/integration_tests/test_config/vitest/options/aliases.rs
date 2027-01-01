use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) struct AliasSite {
    pub(in crate::integration_tests::test_config) path: PathBuf,
    pub(in crate::integration_tests::test_config) line: u32,
    pub(in crate::integration_tests::test_config) offset: u32,
}

#[derive(Clone, Debug)]
pub(in crate::integration_tests::test_config) enum AliasTarget {
    Resolved(String),
    Cwd { rel: PathBuf, site: UnreadVitestAlias },
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::integration_tests::test_config) enum AliasState {
    #[default]
    Absent,
    Known,
    Unknown,
}

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct VitestAliases {
    pub(in crate::integration_tests::test_config) state: AliasState,
    /// Readable `(find, target)` pairs retained for test planning even when
    /// a sibling entry was unreadable (`state == AliasState::Unknown`).
    pub(in crate::integration_tests::test_config) readable: Vec<(String, AliasTarget)>,
    /// Explicit unreadable `resolve`, `resolve.alias`, or `test.alias` sites.
    pub(in crate::integration_tests::test_config) unread: Vec<UnreadVitestAlias>,
}

impl VitestAliases {
    pub(in crate::integration_tests::test_config) fn empty_vite() -> Self {
        Self {
            state: AliasState::Known,
            readable: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn unknown_silent() -> Self {
        Self {
            state: AliasState::Unknown,
            readable: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn unknown_at(
        path: PathBuf,
        line: u32,
        offset: u32,
        field: &'static str,
    ) -> Self {
        let unread = vec![UnreadVitestAlias { path, line, offset, field }];
        Self { state: AliasState::Unknown, readable: Vec::new(), unread }
    }

    pub(in crate::integration_tests::test_config) fn from_read(
        readable: Vec<(String, AliasTarget)>,
        mut unread: Vec<UnreadVitestAlias>,
    ) -> Self {
        unread.sort();
        unread.dedup();
        let state = if unread.is_empty() { AliasState::Known } else { AliasState::Unknown };
        Self { state, readable, unread }
    }

    pub(in crate::integration_tests::test_config) fn is_absent(&self) -> bool {
        self.state == AliasState::Absent && self.readable.is_empty() && self.unread.is_empty()
    }

    pub(in crate::integration_tests::test_config) fn obscure(&mut self) {
        self.state = AliasState::Unknown;
    }

    pub(in crate::integration_tests::test_config) fn mark_unread(
        &mut self,
        site: Option<&AliasSite>,
        field: &'static str,
    ) {
        self.state = AliasState::Unknown;
        if let Some(site) = site {
            self.unread.push(UnreadVitestAlias {
                path: site.path.clone(),
                line: site.line,
                offset: site.offset,
                field,
            });
            self.unread.sort();
            self.unread.dedup();
        }
    }

    pub(in crate::integration_tests::test_config) fn materialize(
        self,
        cwd_root: Option<&Path>,
    ) -> (Vec<(String, String)>, RuntimeAliases, Vec<UnreadVitestAlias>) {
        let mut resolved = Vec::with_capacity(self.readable.len());
        let mut unread = self.unread;
        let mut unresolved_cwd = false;
        for (find, target) in self.readable {
            match target {
                AliasTarget::Resolved(path) => resolved.push((find, path)),
                AliasTarget::Cwd { rel, site } => {
                    if let Some(root) = cwd_root {
                        let abs = crate::codebase::ts_resolver::normalize_path(
                            &no_mistakes_invocation::RepoPath::resolve_native_path(root, &rel),
                        );
                        resolved.push((
                            find,
                            no_mistakes_invocation::RepoPath::slash_os_display(&abs),
                        ));
                    } else {
                        unresolved_cwd = true;
                        unread.push(site);
                    }
                }
            }
        }
        unread.sort();
        unread.dedup();
        let runtime = match self.state {
            AliasState::Absent => RuntimeAliases::Absent,
            AliasState::Unknown => RuntimeAliases::Unknown,
            AliasState::Known if unresolved_cwd || !unread.is_empty() => RuntimeAliases::Unknown,
            AliasState::Known => RuntimeAliases::Vite(resolved.clone()),
        };
        (resolved, runtime, unread)
    }
}

// First match wins. Put test aliases before resolve aliases and later mergeConfig parts first.
pub(in crate::integration_tests::test_config) fn combined_vitest_aliases(
    mut preferred: VitestAliases,
    fallback: VitestAliases,
) -> VitestAliases {
    use AliasState::{Absent, Known, Unknown};
    let state = match (preferred.state, fallback.state) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Absent, other) | (other, Absent) => other,
        (Known, Known) => Known,
    };
    preferred.readable.extend(fallback.readable);
    preferred.unread.extend(fallback.unread);
    preferred.unread.sort();
    preferred.unread.dedup();
    VitestAliases {
        state,
        readable: preferred.readable,
        unread: preferred.unread,
    }
}

impl Options {
    /// Drops the `exclude` patterns of the names that change in this module. An `include`
    /// that uses one keeps its patterns, but it can match more tests.
    pub(in crate::integration_tests::test_config) fn settle_lists(
        &mut self,
        module: &Path,
        is_outdated: impl Fn(&ListSource) -> bool,
    ) {
        let is_stale = |source: &ListSource| source.module == module && is_outdated(source);
        for list in &mut self.suites.in_source {
            list.incomplete |= is_stale(&list.source);
        }
        if self.test_alias_sources.iter().any(is_stale) {
            self.test_aliases.mark_unread(self.test_alias_site.as_ref(), "test.alias");
        }
        if self.alias_sources.iter().any(is_stale) {
            self.aliases.mark_unread(self.alias_site.as_ref(), "resolve.alias");
        }
        let includes = self.include_sources.iter();
        for source in includes.filter(|source| is_stale(source)) {
            self.include_gap.unread = true;
            // The new field can also be `projects`, which replaces the config's own patterns.
            self.incomplete_projects |= source.bare;
        }
        self.exclude_sources.retain(|source| {
            let changed = is_stale(source);
            if changed {
                self.unread_exclude = true;
                if let Some(exclude) = &mut self.exclude {
                    exclude.retain(|pattern| !source.patterns.contains(pattern));
                }
            }
            !changed
        });
    }
}
