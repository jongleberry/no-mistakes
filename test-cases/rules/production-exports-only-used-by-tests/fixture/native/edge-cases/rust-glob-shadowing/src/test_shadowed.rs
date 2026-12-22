use crate::*;

#[cfg(test)]
fn test_same_mod_item() -> i32 { 0 }

#[cfg(test)]
fn helper_with_param(test_param: fn() -> i32) -> i32 {
    test_param()
}

#[test]
fn test_shadowed_references() {
    use crate::other::alt_fn as test_renamed_use;
    use crate::other::test_explicit_use;
    let _ = test_explicit_use() + test_renamed_use() + test_same_mod_item();

    let _ = test_block_item();
    fn test_block_item() -> i32 { 0 }

    let test_local_var = 42;
    assert_eq!(test_local_var, 42);

    let _ = helper_with_param(|| 0);

    let closure = |test_closure_param: fn() -> i32| test_closure_param();
    let _ = closure(|| 0);

    if let Some(test_pattern_binding) = Some(|| 0) {
        let _ = test_pattern_binding();
    }

    {
        #[cfg(unix)]
        use crate::ambig_a::*;
        #[cfg(not(unix))]
        use crate::ambig_b::*;
        let _ = ambig_test();
    }
}

#[test]
fn test_unshadowed_reference() {
    let _ = test_unshadowed_glob();
}
