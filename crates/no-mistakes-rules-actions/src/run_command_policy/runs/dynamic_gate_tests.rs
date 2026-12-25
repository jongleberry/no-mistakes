use super::*;
use tests::*;

#[test]
fn multi_token_dynamic_words_and_value_flags_stay_sound() {
    let when_gate = compile_yaml(
        "commands:\n  - command: [git, push]\n    whenAnyArgs: [[origin, main]]\n    requireArgs: [--force-with-lease]\n",
    );
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &when_gate)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("git push upstream feature", &when_gate).is_empty());
    assert!(matches!(
        scan_script("git push origin main", &when_gate)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let unless_gate = compile_yaml(
        "commands:\n  - command: [git, push]\n    unlessAnyArgs: [[origin, main]]\n    requireArgs: [--force-with-lease]\n",
    );
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &unless_gate)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("git push origin main", &unless_gate).is_empty());
    assert!(matches!(
        scan_script("git push upstream feature", &unless_gate)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let required = compile_yaml(
        "commands:\n  - command: [git, push]\n    requireArgs: [[origin, main]]\n  - command: [tool, run]\n    requireArgs: [[--opt, alpha, beta]]\n",
    );
    assert!(scan_script("git push origin main", &required).is_empty());
    assert!(matches!(
        scan_script(r#"git push "$REMOTE" main"#, &required)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script("git push upstream feature", &required)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script("tool run --opt alpha beta", &required).is_empty());
    assert!(matches!(
        scan_script(r#"tool run --opt "$NAME" beta"#, &required)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script("tool run --opt other beta", &required)[0].kind,
        HitKind::MissingRequired { .. }
    ));

    let flags = compile_yaml(
        "commands:\n  - command: [tool, run]\n    valueFlags: [--label]\n    whenAnyArgs: [--write]\n    requireArgs: [--confirm]\n  - command: [tool, emit]\n    valueFlags: [--label]\n    requireArgs: [[-o, a, b]]\n  - command: [gh, api]\n    valueFlags: [-f, -F, --field, --raw-field, -X, --method]\n    unlessAnyArgs: [graphql]\n    requireAnyArgs: [--method, -X]\n",
    );
    assert!(matches!(
        scan_script(r#"tool run --label "--" --write"#, &flags)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script(r#"tool run -- --write"#, &flags).is_empty());
    assert!(matches!(
        scan_script(r#"tool emit --label "-o" a b"#, &flags)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(scan_script("tool emit -o a b", &flags).is_empty());
    assert!(matches!(
        scan_script(r#"gh api -f x=1 "$1zz""#, &flags)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(matches!(
        scan_script(r#"gh api -f x=1 "$1""#, &flags)[0].kind,
        HitKind::Unanalyzable { .. }
    ));

    let dyn_gates = compile_yaml(
        "commands:\n  - command: [tool, run]\n    valueFlags: [--label]\n    whenAnyArgs: [--write]\n    requireArgs: [--confirm]\n  - command: [tool, emit]\n    valueFlags: [--label]\n    unlessAnyArgs: [exempt]\n    requireArgs: [--strict]\n",
    );
    assert!(matches!(
        scan_script(r#"tool run "$MODE""#, &dyn_gates)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("tool run resource", &dyn_gates).is_empty());
    assert!(scan_script("tool run --write --confirm", &dyn_gates).is_empty());
    assert!(matches!(
        scan_script("tool run --write", &dyn_gates)[0].kind,
        HitKind::MissingRequired { .. }
    ));
    assert!(matches!(
        scan_script(r#"tool emit "$OPT" exempt"#, &dyn_gates)[0].kind,
        HitKind::Unanalyzable { .. }
    ));
    assert!(scan_script("tool emit exempt", &dyn_gates).is_empty());
    assert!(matches!(
        scan_script("tool emit --label exempt resource", &dyn_gates)[0].kind,
        HitKind::MissingRequired { .. }
    ));
}
