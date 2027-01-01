use super::*;

#[test]
fn incomplete_alias_bindings_retain_the_original_executor_escape() {
    super::fixture("executor-alias.ts", |program, source, mut ts| {
        // A partial supplied binding table must not consume an untracked alias.
        std::sync::Arc::make_mut(ts.module_bindings.as_mut().unwrap())
            .bindings
            .retain(|binding| binding.name != "run");
        let profile = EmbeddedSqlOptions::configured("@example/db", &[]);
        let result = collect(program, &ts, source, &[profile]);
        assert_eq!(result.profiles[0].1.len(), 1);
        assert_eq!(result.profiles[0].1[0].line, 3);
        assert!(matches!(result.profiles[0].1[0].input, Input::Unknown));
    });
}
