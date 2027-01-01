use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct VitestAliases {
    pub(in crate::integration_tests::test_config) runtime: RuntimeAliases,
    /// Readable `(find, replacement)` pairs retained for test planning even when
    /// a sibling entry was unreadable (`runtime == RuntimeAliases::Unknown`).
    pub(in crate::integration_tests::test_config) readable: Vec<(String, String)>,
    /// Explicit unreadable `resolve`, `resolve.alias`, or `test.alias` sites.
    pub(in crate::integration_tests::test_config) unread: Vec<UnreadVitestAlias>,
}

impl VitestAliases {
    pub(in crate::integration_tests::test_config) fn empty_vite() -> Self {
        Self {
            runtime: RuntimeAliases::Vite(Vec::new()),
            readable: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn unknown_silent() -> Self {
        Self {
            runtime: RuntimeAliases::Unknown,
            readable: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub(in crate::integration_tests::test_config) fn unknown_at(
        path: PathBuf,
        line: u32,
        field: &'static str,
    ) -> Self {
        Self {
            runtime: RuntimeAliases::Unknown,
            readable: Vec::new(),
            unread: vec![UnreadVitestAlias { path, line, field }],
        }
    }

    pub(in crate::integration_tests::test_config) fn from_read(
        readable: Vec<(String, String)>,
        mut unread: Vec<UnreadVitestAlias>,
    ) -> Self {
        unread.sort();
        unread.dedup();
        let runtime = if unread.is_empty() {
            RuntimeAliases::Vite(readable.clone())
        } else {
            RuntimeAliases::Unknown
        };
        Self {
            runtime,
            readable,
            unread,
        }
    }

    pub(in crate::integration_tests::test_config) fn is_absent(&self) -> bool {
        matches!(self.runtime, RuntimeAliases::Absent)
            && self.readable.is_empty()
            && self.unread.is_empty()
    }

    pub(in crate::integration_tests::test_config) fn obscure(&mut self) {
        self.runtime = RuntimeAliases::Unknown;
    }

    pub(in crate::integration_tests::test_config) fn mark_unread(
        &mut self,
        site: Option<&(PathBuf, u32)>,
        field: &'static str,
    ) {
        self.runtime = RuntimeAliases::Unknown;
        if let Some((path, line)) = site {
            self.unread.push(UnreadVitestAlias {
                path: path.clone(),
                line: *line,
                field,
            });
            self.unread.sort();
            self.unread.dedup();
        }
    }
}

// First match wins. Put test aliases before resolve aliases and later mergeConfig parts first.
pub(super) fn combined_aliases(
    preferred: RuntimeAliases,
    fallback: RuntimeAliases,
) -> RuntimeAliases {
    use RuntimeAliases::{Absent, Unknown, Vite};
    match (preferred, fallback) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Absent, aliases) | (aliases, Absent) => aliases,
        (Vite(mut aliases), Vite(other)) => {
            aliases.extend(other);
            Vite(aliases)
        }
    }
}

pub(in crate::integration_tests::test_config) fn combined_vitest_aliases(
    mut preferred: VitestAliases,
    fallback: VitestAliases,
) -> VitestAliases {
    preferred.readable.extend(fallback.readable);
    preferred.unread.extend(fallback.unread);
    preferred.unread.sort();
    preferred.unread.dedup();
    VitestAliases {
        runtime: combined_aliases(preferred.runtime, fallback.runtime),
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
            self.test_aliases
                .mark_unread(self.test_alias_site.as_ref(), "test.alias");
        }
        if self.alias_sources.iter().any(is_stale) {
            self.aliases
                .mark_unread(self.alias_site.as_ref(), "resolve.alias");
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
