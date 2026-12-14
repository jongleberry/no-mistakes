use super::bindings::call_bindings_shape_valid;
use serde_yaml::Value;

fn job(yaml: &str) -> Value {
    serde_yaml::from_str(yaml).unwrap()
}

#[test]
fn call_bindings_require_unique_scalar_names() {
    for yaml in [
        "uses: owner/repo/.github/workflows/a.yml@main",
        "with:\n  enabled: true",
        "secrets: inherit",
        "secrets:\n  token: '${{ secrets.TOKEN }}'",
        "secrets:\n  token: '${{ needs.setup.outputs.token }}'",
        "secrets:\n  token: '${{ github.token }}'",
        "secrets:\n  token: \"${{ strategy['job-total'] }}\"",
        "secrets:\n  token: '${{ matrix.token }}'",
        "secrets:\n  token: '${{ inputs.token }}'",
        "secrets:\n  token: '${{ vars.TOKEN }}'",
    ] {
        assert!(call_bindings_shape_valid(&job(yaml)), "{yaml}");
    }
    for yaml in [
        "with: true",
        "with:\n  arg: []",
        "with:\n  Name: yes\n  name: no",
        "secrets: all",
        "secrets: INHERIT",
        "secrets: []",
        "secrets:\n  token: null",
        "secrets:\n  Token: one\n  token: two",
        "secrets:\n  token: '${{ success() }}'",
        "secrets:\n  token: '${{ steps.setup.outputs.token }}'",
        "secrets:\n  token: '${{ env.TOKEN }}'",
    ] {
        assert!(!call_bindings_shape_valid(&job(yaml)), "{yaml}");
    }
}
