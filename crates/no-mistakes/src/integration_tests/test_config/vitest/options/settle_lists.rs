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
