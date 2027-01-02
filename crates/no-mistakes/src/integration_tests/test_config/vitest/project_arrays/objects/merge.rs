use crate::integration_tests::test_config::vitest::Options;

pub(super) fn merge_options(base: &mut Options, mut next: Options) {
    merge_setup_fields(base, &mut next);
    if next.plugins_declared {
        base.plugins_declared = true;
        base.unread_storybook = next.unread_storybook;
        base.storybook = next.storybook;
    }
    base.conditions = std::mem::take(&mut base.conditions).merged(next.conditions);
    if next.nested_test_scope || !next.test_aliases.is_absent() {
        base.test_aliases = next.test_aliases;
        base.test_alias_sources = next.test_alias_sources;
        base.test_alias_site = next.test_alias_site;
    }
    if !next.aliases.is_absent() {
        base.aliases = next.aliases;
        base.alias_sources = next.alias_sources;
        base.alias_site = next.alias_site;
    }
    if next.nested_test_scope || (!base.nested_test_scope && next.concurrent.is_some()) {
        base.concurrent = next.concurrent;
    }
    if next.nested_test_scope {
        base.deadlines = next.deadlines;
    } else if !base.nested_test_scope {
        base.deadlines.overlay(next.deadlines);
    }
    if next.nested_test_scope {
        base.suites = next.suites;
    } else if !base.nested_test_scope {
        base.suites.overlay(next.suites);
    }
    base.enabled = next.enabled.or(base.enabled);
    if next.name.is_some() {
        base.name = next.name;
    }
    if next.nested_test_scope {
        base.clear_test_root();
    }
    if let Some((outer, unread)) = next.shadowed_root {
        if outer.is_some() || unread {
            base.set_root(false, (outer, unread));
        }
        base.set_root(true, (next.root, next.unread_root));
    } else if next.root.is_some() || next.unread_root {
        base.set_root(false, (next.root, next.unread_root));
    }
    if next.nested_test_scope || next.discovery_dir.is_some() {
        base.discovery_dir = next.discovery_dir;
    }
    if next.include.is_some() {
        base.include = next.include;
        base.include_gap = next.include_gap;
        base.include_sources = next.include_sources;
    } else {
        base.include_sources.extend(next.include_sources);
    }
    if next.exclude.is_some() {
        base.exclude = next.exclude;
        base.unread_exclude = next.unread_exclude;
        base.exclude_sources = next.exclude_sources;
    }
    if next.extends.is_some() {
        base.extends = next.extends;
    }
    if next.deadline_extends.is_some() {
        base.deadline_extends = next.deadline_extends;
    }
    if next.workers_plugin_inputs.is_some() {
        base.workers_plugin_inputs = next.workers_plugin_inputs;
    }
    base.nested_test_scope |= next.nested_test_scope;
    base.incomplete_projects |= next.incomplete_projects;
    base.proven_only |= next.proven_only;
    base.hidden_fields |= next.hidden_fields;
    base.hidden_root |= next.hidden_root;
    base.replaced_fields |= next.replaced_fields;
}

fn merge_setup_fields(base: &mut Options, next: &mut Options) {
    if next.nested_test_scope {
        // A nested `test` object replaces outer setup fields even when it
        // leaves them absent; subsequent outer spreads cannot restore them.
        base.modules = std::mem::take(&mut next.modules);
        base.setup_files = next.setup_files.take();
        base.global_setup = next.global_setup.take();
        base.workers_pool = next.workers_pool;
        base.workers_pool_inputs = next.workers_pool_inputs.take();
        base.setup_files_cleared = next.setup_files_cleared;
        base.global_setup_cleared = next.global_setup_cleared;
    } else if !base.nested_test_scope {
        base.modules.extend(std::mem::take(&mut next.modules));
        if next.setup_files.is_some() {
            base.setup_files = next.setup_files.take();
            base.setup_files_cleared = next.setup_files_cleared;
        }
        if next.global_setup.is_some() {
            base.global_setup = next.global_setup.take();
            base.global_setup_cleared = next.global_setup_cleared;
        }
        if next.workers_pool.is_some() {
            base.workers_pool = next.workers_pool;
        }
        if next.workers_pool_inputs.is_some() {
            base.workers_pool_inputs = next.workers_pool_inputs.take();
        }
    }
}

impl Options {
    // Keep the outer root (including an unread value) while test.root wins.
    // An undefined test.root is absent, so it clears any earlier nested value
    // and leaves the outer root visible. A shallow replacement of test does too.
    pub(super) fn set_root(
        &mut self,
        nested: bool,
        (root, unread): (Option<std::path::PathBuf>, bool),
    ) {
        if nested {
            if root.is_none() && !unread {
                self.clear_test_root();
                return;
            }
            if self.shadowed_root.is_none() {
                self.shadowed_root = Some((self.root.take(), self.unread_root));
            }
        } else if let Some(outer) = &mut self.shadowed_root {
            *outer = (root, unread);
            return;
        }
        self.root = root;
        self.unread_root = unread;
    }

    pub(super) fn clear_test_root(&mut self) {
        if let Some((root, unread)) = self.shadowed_root.take() {
            self.root = root;
            self.unread_root = unread;
        }
    }
}

impl Options {
    pub(super) fn clear_replaced_test_fields(&mut self) {
        self.conditions.browser = None;
        self.clear_test_root();
        self.test_aliases = Default::default();
        self.test_alias_sources.clear();
        self.test_alias_site = None;
        self.suites = Default::default();
        self.name = None;
        self.discovery_dir = None;
        self.include = None;
        self.include_gap = Default::default();
        self.include_sources.clear();
        self.exclude = None;
        self.unread_exclude = false;
        self.exclude_sources.clear();
        self.modules = Default::default();
        self.setup_files = None;
        self.global_setup = None;
        self.workers_pool = None;
        self.workers_pool_inputs = None;
        self.setup_files_cleared = false;
        self.global_setup_cleared = false;
        self.deadlines = Default::default();
    }
}
