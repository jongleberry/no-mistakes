use super::super::Options;

pub(in crate::integration_tests::test_config::playwright::project_arrays::objects) fn merge_options(
    base: &mut Options,
    next: Options,
) {
    base.declaration_unproven |= next.declaration_unproven;
    if next.dependencies.is_some() {
        base.dependencies = next.dependencies;
    }
    base.deadlines.overlay(next.deadlines);
    if next.base_url.is_some() {
        base.base_url = next.base_url;
    }
    if next.test_id_attribute.is_some() {
        base.test_id_attribute = next.test_id_attribute;
    }
    if next.browser_use.is_some() {
        base.browser_use = next.browser_use;
        base.storage_state.merge(next.storage_state);
    }
    if next.name_unresolved || next.name.is_some() {
        base.name_unresolved = next.name_unresolved;
        if next.name.is_some() {
            base.name = next.name;
        }
    }
    if next.test_dir.is_some()
        || next.directory_accessor.is_some()
        || next.directory_error.is_some()
    {
        base.directory_accessor = next.directory_accessor;
        base.directory_error = next.directory_error;
        base.test_dir = next.test_dir;
        base.directory_unknown = next.directory_unknown;
    } else {
        base.directory_unknown |= next.directory_unknown;
    }
    if next.test_match_defined || next.test_match.is_some() {
        base.test_match_defined = true;
        base.test_match = next.test_match;
    }
    if next.test_ignore_defined || next.test_ignore.is_some() {
        base.test_ignore_defined = true;
        base.test_ignore = next.test_ignore;
    }
}
