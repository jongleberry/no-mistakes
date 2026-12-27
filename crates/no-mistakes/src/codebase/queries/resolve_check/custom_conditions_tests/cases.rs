use super::{assert_rows, RowCase};

#[test]
fn resolve_check_applies_custom_conditions_across_modes_and_overrides() {
    let cases: &[RowCase<'_>] = &[
        (
            "reader.cts",
            None,
            true,
            &[
                ("reef/tide", "static", "resolved", Some("tide.ts")),
                ("#beacon", "static", "external", None),
                ("reef/tide", "type", "resolved", Some("tide.ts")),
                (
                    "reef/tide-types",
                    "type",
                    "resolved",
                    Some("tide-types.d.ts"),
                ),
                ("reef/tide-types", "require", "resolved", Some("tide.ts")),
                ("#beacon", "type", "external", None),
            ],
        ),
        (
            "reader.cts",
            Some("tsconfig.no-conditions.json"),
            false,
            &[
                ("reef/tide", "static", "unresolved", None),
                ("#beacon", "static", "unresolved", None),
                ("reef/tide", "type", "unresolved", None),
                ("reef/tide-types", "type", "unresolved", None),
                ("reef/tide-types", "require", "unresolved", None),
                ("#beacon", "type", "unresolved", None),
            ],
        ),
        (
            "packages/kelp/src/use.ts",
            None,
            true,
            &[(
                "kelp/frond",
                "static",
                "resolved",
                Some("packages/kelp/src/frond.ts"),
            )],
        ),
        (
            "packages/kelp/src/use.ts",
            Some("tsconfig.no-conditions.json"),
            false,
            &[("kelp/frond", "static", "unresolved", None)],
        ),
        (
            "packages/kelp/src/use-equals.cts",
            None,
            true,
            &[
                (
                    "kelp/frond",
                    "type",
                    "resolved",
                    Some("packages/kelp/src/frond.ts"),
                ),
                (
                    "kelp/frond",
                    "require",
                    "resolved",
                    Some("packages/kelp/src/frond.ts"),
                ),
            ],
        ),
        (
            "packages/kelp/src/use-equals.cts",
            Some("tsconfig.no-conditions.json"),
            false,
            &[
                ("kelp/frond", "type", "unresolved", None),
                ("kelp/frond", "require", "unresolved", None),
            ],
        ),
        (
            "inherited/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "replaced/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("beta.ts")),
                ("reef/only-beta", "static", "resolved", Some("beta.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "cleared-null/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "cleared-empty/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "extends-array-clear/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "order/entry.ts",
            None,
            true,
            &[
                ("reef/order-ab", "static", "resolved", Some("alpha.ts")),
                ("reef/order-ba", "static", "resolved", Some("beta.ts")),
                (
                    "reef/default-first",
                    "static",
                    "resolved",
                    Some("fallback.ts"),
                ),
            ],
        ),
        (
            "mode-node16/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "mode-implicit-bundler/entry.ts",
            None,
            true,
            &[("reef/only-alpha", "static", "resolved", Some("alpha.ts"))],
        ),
        (
            "mode-node10/entry.ts",
            None,
            false,
            &[
                ("reef/order-ab", "static", "resolved", Some("fallback.ts")),
                ("reef/only-alpha", "static", "unresolved", None),
            ],
        ),
        (
            "mode-node10/entry.ts",
            Some("base-alpha.json"),
            true,
            &[
                ("reef/order-ab", "static", "resolved", Some("alpha.ts")),
                ("reef/only-alpha", "static", "resolved", Some("alpha.ts")),
            ],
        ),
        (
            "mode-classic/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
        (
            "mode-implicit-amd/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
        (
            "mode-downgraded/entry.ts",
            None,
            false,
            &[("reef/only-alpha", "static", "unresolved", None)],
        ),
    ];

    for case in cases {
        assert_rows(*case);
    }
}
