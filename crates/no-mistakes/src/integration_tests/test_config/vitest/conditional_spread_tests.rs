use super::parse_program_with_resolver;
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};

#[test]
fn conditional_spread_omits_key_rejects_reassigned_bindings_and_computed_values() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/vitest-initializer-mutation/siblings"),
    );
    let tsconfig = TsConfig::default();
    let resolver = ImportResolver::new(&tsconfig);
    for value in ["reassigned", "computed-value"] {
        let path = root.join(format!("conditional-spread-{value}.config.mts"));
        let source = std::fs::read_to_string(&path).unwrap();
        let projects = crate::ast::with_program(&path, &source, |program, source| {
            parse_program_with_resolver(program, source, &path, &root, &root, &resolver, None)
        })
        .unwrap()
        .unwrap();
        assert_eq!(projects.len(), 1, "{value}");
        assert_ne!(projects[0].policy_name.as_deref(), Some("local"), "{value}");
        assert_ne!(
            projects[0].include,
            vec!["backend/good.test.mts"],
            "{value}"
        );
    }
}
