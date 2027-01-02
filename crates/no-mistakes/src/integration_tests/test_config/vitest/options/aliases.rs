use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) struct AliasSite {
    pub(in crate::integration_tests::test_config) path: PathBuf,
    pub(in crate::integration_tests::test_config) line: u32,
    pub(in crate::integration_tests::test_config) offset: u32,
}

#[derive(Clone, Debug)]
pub(in crate::integration_tests::test_config) enum AliasTarget {
    Resolved(
        String,
        Option<crate::integration_tests::types::AliasResourceSite>,
    ),
    Cwd {
        rel: PathBuf,
        site: UnreadVitestAlias,
    },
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
    pub(in crate::integration_tests::test_config) readable: Vec<(AliasFind, AliasTarget)>,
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
        let unread = vec![UnreadVitestAlias {
            path,
            line,
            offset,
            field,
        }];
        Self {
            state: AliasState::Unknown,
            readable: Vec::new(),
            unread,
        }
    }

    pub(in crate::integration_tests::test_config) fn from_read(
        readable: Vec<(AliasFind, AliasTarget)>,
        mut unread: Vec<UnreadVitestAlias>,
    ) -> Self {
        unread.sort();
        unread.dedup();
        let state = if unread.is_empty() {
            AliasState::Known
        } else {
            AliasState::Unknown
        };
        Self {
            state,
            readable,
            unread,
        }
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
    ) -> (Vec<AliasEntry>, RuntimeAliases, Vec<UnreadVitestAlias>) {
        let mut resolved = Vec::with_capacity(self.readable.len());
        let mut unread = self.unread;
        let mut unresolved_cwd = false;
        for (find, target) in self.readable {
            match target {
                AliasTarget::Resolved(target, resource_site) => resolved.push(AliasEntry {
                    find,
                    target,
                    resource_site,
                }),
                AliasTarget::Cwd { rel, site } => {
                    if let Some(root) = cwd_root {
                        let abs = crate::codebase::ts_resolver::normalize_path(
                            &no_mistakes_invocation::RepoPath::resolve_native_path(root, &rel),
                        );
                        resolved.push(AliasEntry {
                            find,
                            target: no_mistakes_invocation::RepoPath::slash_os_display(&abs),
                            resource_site: None,
                        });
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
            AliasState::Known => resolved
                .iter()
                .map(|entry| match &entry.find {
                    AliasFind::Prefix(key) => Some((key.clone(), entry.target.clone())),
                    AliasFind::Regex(_) => None,
                })
                .collect::<Option<Vec<_>>>()
                .map_or(RuntimeAliases::Unknown, RuntimeAliases::Vite),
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
