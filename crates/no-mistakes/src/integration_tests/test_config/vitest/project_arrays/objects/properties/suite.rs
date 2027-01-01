fn merge_suite(options: &mut Options, key: &str, value: &Expression<'_>, ctx: &mut Ctx<'_, '_>) {
    // An explicit empty include disables this suite without invalidating its project.
    let previous = std::mem::replace(&mut ctx.test_scope, TestScope::Suite);
    let parsed = super::expression_object_options(value, ctx);
    ctx.test_scope = previous;
    let nested = parsed.ok().flatten().unwrap_or_else(|| Options {
        incomplete_projects: true,
        ..Options::default()
    });
    let suite = options.suites.get_mut(key);
    suite.unresolved = (nested.incomplete_projects
        || nested.hidden_fields
        || nested.unread_exclude
        || nested.include_gap.unread
        || nested.unresolved_entry)
        .then(|| ctx.path.to_owned());
    suite.enabled = nested
        .enabled
        .map(|flag| flag.map_err(|()| ctx.path.to_owned()));
    suite.include = nested.include;
    suite.exclude = nested.exclude;
}
