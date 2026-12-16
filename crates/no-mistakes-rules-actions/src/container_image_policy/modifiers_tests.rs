use super::*;
use tests::*;
#[test]
fn modifier_expansion_crlf_dockerhub_cache_and_error_paths() {
    assert!(registry_allowed("alpine:3.20", &["docker.io".into()]));
    assert!(registry_allowed(
        "alpine:3.20",
        &["docker.io/library/".into()]
    ));
    assert!(registry_allowed("myorg/app:1", &["docker.io".into()]));
    assert!(!registry_allowed(
        "myorg/app:1",
        &["docker.io/library/".into()]
    ));
    assert!(registry_allowed(
        "index.docker.io/library/alpine:3.20",
        &["docker.io".into()]
    ));
    assert!(registry_allowed(
        "docker.io/alpine:3.20",
        &["docker.io/library/".into()]
    ));
    assert!(registry_allowed(
        "index.docker.io/alpine:3.20",
        &["docker.io/library/".into()]
    ));
    assert!(registry_allowed("alpine:3.20", &["index.docker.io".into()]));
    assert!(registry_allowed(
        "localhost:5000/app:1",
        &["localhost:5000".into()]
    ));
    assert!(!registry_allowed(
        "REGISTRY/acme/tool:1",
        &["docker.io".into()]
    ));
    assert!(registry_allowed(
        "REGISTRY/acme/tool:1",
        &["registry/acme/".into()]
    ));

    let mut scope = ArgScope::default();
    scope.insert(
        "BASE".into(),
        ArgValue::Known(format!("ghcr.io/acme/app:1@sha256:{DIGEST}")),
    );
    scope.insert("BIG".into(), ArgValue::Known("a".repeat(40_000)));
    assert!(eval_var_expr("MISSING:-$BASE", &scope, None)
        .unwrap()
        .starts_with("ghcr.io/acme/"));
    assert!(eval_var_expr("MISSING:-${BASE}", &scope, None)
        .unwrap()
        .starts_with("ghcr.io/acme/"));
    assert!(eval_var_expr("MISSING:-$UNSET", &scope, None).is_err());
    assert!(eval_var_expr("123", &scope, None).is_err());
    assert!(eval_var_expr("BASE:=x", &scope, None).is_err());
    assert!(expand_param_value(&format!("'{}'", "x".repeat(70_000)), &scope, None).is_err());
    assert_eq!(
        expand_param_value("\"a\\\"b\\\\c\"", &scope, None).unwrap(),
        "a\"b\\c"
    );
    assert!(eval_var_expr(
        "A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-x}}}}}}}}}",
        &scope,
        None
    )
    .is_err());
}
