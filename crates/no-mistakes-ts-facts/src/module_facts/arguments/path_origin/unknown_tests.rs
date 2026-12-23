use super::super::super::{AliasSafety, EnvDiagnostic};
use super::*;

fn captured_env() -> PathOrigin {
    PathOrigin {
        env_diagnostic: Some(Box::new(EnvDiagnostic {
            name: "SCAN_ROOT".to_owned(),
            fallback: None,
            captured: true,
            line: 3,
        })),
        ..PathOrigin::unknown()
    }
}

fn captured_getter() -> PathOrigin {
    PathOrigin {
        captured_getter: Some(42),
        ..PathOrigin::unknown()
    }
}

#[test]
fn an_unknown_origin_that_names_a_cause_is_never_shared() {
    for cause in [captured_env(), captured_getter()] {
        // Equality cannot tell them apart, so sharing must not rely on it.
        assert_eq!(cause, PathOrigin::unknown());
        for cause_first in [true, false] {
            let mut file = AliasSafety::default();
            let mut share = |named: bool| {
                file.share_origin(if named {
                    cause.clone()
                } else {
                    PathOrigin::unknown()
                })
            };
            let [first, second] = [share(cause_first), share(!cause_first)];
            let (named, plain) = if cause_first {
                (first, second)
            } else {
                (second, first)
            };
            assert!(!Arc::ptr_eq(&named, &plain));
            assert_eq!(named.env_diagnostic, cause.env_diagnostic);
            assert_eq!(named.captured_getter, cause.captured_getter);
            assert_eq!(plain.env_diagnostic, None);
            assert_eq!(plain.captured_getter, None);
            assert!(Arc::ptr_eq(&plain, &share(false)));
        }
    }
}
