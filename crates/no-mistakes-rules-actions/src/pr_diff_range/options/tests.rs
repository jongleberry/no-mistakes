use super::{compile, validate_options, Options};

#[test]
fn invalid_revision_pair_options_are_rejected() {
    for bad in [
        "unknownKey: true",
        "requireConsistentRevisionPairs: \"yes\"",
    ] {
        let parsed: Result<Options, _> = serde_yaml::from_str(bad);
        assert!(parsed.is_err(), "expected yaml error for:\n{bad}");
    }

    for bad in [
        "revisionPairs:\n  - {}\n",
        "revisionPairs:\n  - baseEnv: BASE\n",
        "revisionPairs:\n  - headEnv: HEAD\n",
        "revisionPairs:\n  - baseEnv: '   '\n    headEnv: HEAD\n",
        "revisionPairs:\n  - baseEnv: BASE\n    headFlag: --head\n",
        "revisionPairs:\n  - baseEnv: BASE\n    headEnv: BASE\n",
        "revisionPairs:\n  - baseEnv: 123BAD\n    headEnv: HEAD\n",
        "revisionPairs:\n  - baseEnv: A-B\n    headEnv: HEAD\n",
        "revisionPairs:\n  - baseEnv: BASE\n    headEnv: 123BAD\n",
        "revisionPairs:\n  - baseInput: base\n",
        "revisionPairs:\n  - headInput: head\n",
        "revisionPairs:\n  - baseInput: ' '\n    headInput: head\n",
        "revisionPairs:\n  - baseInput: base\n    headInput: ' '\n",
        "revisionPairs:\n  - baseFlag: --base\n",
        "revisionPairs:\n  - headFlag: --head\n",
        "revisionPairs:\n  - baseFlag: '-'\n    headFlag: --head\n",
        "revisionPairs:\n  - baseFlag: base\n    headFlag: --head\n",
        "revisionPairs:\n  - baseFlag: --base\n    headFlag: head\n",
        "revisionPairs:\n  - baseFlag: '--a b'\n    headFlag: --head\n",
    ] {
        let opts: Options = serde_yaml::from_str(bad).unwrap();
        assert!(
            compile(&opts).is_err(),
            "expected compile error for:\n{bad}"
        );
        assert!(
            validate_options(&opts).is_err(),
            "expected validate error for:\n{bad}"
        );
    }
}
