use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture")
        .join(name)
}

#[test]
fn dynamodb_encoded_cursor_check_json_snapshot() {
    let root = fixture("encoded-cursor");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_encoded_cursor",
        &[(
            "encoded-cursor",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["encoded-cursor"]["exitCode"], 1);
    let findings = reports["encoded-cursor"]["report"]["rules"]
        .as_array()
        .unwrap();
    let kept: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] != "dropped.ts")
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    // These loops follow the cursor, but have no page cap.
    let loops = [217, 298, 317, 331].map(|line| ("returned.ts", line, "unbounded-paginator"));
    assert_eq!(kept, loops);
    let overwritten = findings
        .iter()
        .any(|finding| finding["file"] == "dropped.ts" && finding["line"] == 191);
    assert!(overwritten, "`...overrides` can replace the key");
}

#[test]
fn dynamodb_page_helper_check_json_snapshot() {
    let root = fixture("page-helper");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_page_helper",
        &[("page-helper", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = reports["page-helper"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut actual: Vec<_> = rules
        .iter()
        .map(|rule| {
            (
                rule["line"].as_u64().unwrap(),
                rule["target"].as_str().unwrap(),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        [
            (15, "unanalyzable"),
            (17, "dropped-continuation-token"),
            (24, "dropped-continuation-token"),
            (40, "unanalyzable"),
        ]
    );
}

#[test]
fn dynamodb_helper_exit_matrix() {
    let root = fixture("helper-exits");
    let policies = ["report", "advise", "ignore"];
    let cases = policies.map(|policy| (policy, root.clone(), root.join(format!("{policy}.yml"))));
    let drops = [
        "derivedLoss",
        "deletedLoss",
        "caughtLoss",
        "breakLoss",
        "forOfLoss",
        "countedLoss",
        "forInLoss",
        "bare",
        "optional",
        "coalesce",
        "defaultRows",
        "conditional",
        "object",
        "objectDefault",
        "nested",
        "spread",
        "array",
        "map",
        "call",
        "awaited",
        "alias",
        "destructured",
        "assigned",
        "assertion",
        "overwritten",
        "deleted",
        "replaced",
        "discarded",
        "sibling",
        "joined",
        "transformed",
        "sequence",
        "absentOnly",
    ];
    let guards = [
        "plain",
        "guarded",
        "missing",
        "choice",
        "and",
        "saved",
        "defined",
        "nonNull",
        "chain",
        "switched",
        "whileKey",
        "doOnce",
        "protected",
        "oneArm",
        "lateRead",
        "booleanSwitch",
        "savedReturn",
        "falseCase",
    ];
    // Each first request is marked with its return form and argument style.
    // Keep the matrix readable by snapshotting the outcome at each site.
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "dynamodb_helper_exit_matrix",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            for policy in policies {
                let result = &mut reports[policy];
                assert_eq!(result["exitCode"], 1);
                let mut loop_advice = 0;
                let mut outcomes = std::collections::BTreeMap::new();
                for category in ["rules", "advisories"] {
                    for finding in result["report"][category].as_array().unwrap() {
                        if finding["target"] == "per-row-read" {
                            assert_eq!(category, "advisories");
                            loop_advice += 1;
                            continue;
                        }
                        let line = finding["sourceLine"].as_str().unwrap();
                        let (_, site) = line.split_once("// ").unwrap();
                        let target = finding["target"].as_str().unwrap();
                        assert!(outcomes
                            .insert(site.to_owned(), format!("{category}/{target}"))
                            .is_none());
                    }
                }
                assert_eq!(loop_advice, 16);
                let mut expected = std::collections::BTreeMap::new();
                for style in ["Direct", "Options"] {
                    for form in drops {
                        expected.insert(
                            format!("{form} {style}"),
                            "rules/dropped-continuation-token".to_owned(),
                        );
                    }
                    for guard in guards {
                        expected.insert(
                            format!("{guard}Loss {style}"),
                            "rules/dropped-continuation-token".to_owned(),
                        );
                    }
                    if policy != "ignore" {
                        let category = if policy == "report" {
                            "rules"
                        } else {
                            "advisories"
                        };
                        for form in guards.into_iter().chain(["forwarded", "mixedReturn"]) {
                            expected.insert(
                                format!("{form} {style}"),
                                format!("{category}/unanalyzable"),
                            );
                        }
                    }
                }
                assert_eq!(outcomes, expected, "{policy}");
                *result = serde_json::json!(outcomes);
            }
        },
    );
}

#[test]
fn dynamodb_helper_loop_matrix() {
    let root = fixture("helper-loops");
    let policies = ["report", "advise", "ignore"];
    let cases = policies.map(|policy| (policy, root.clone(), root.join(format!("{policy}.yml"))));
    let accepted_direct = [
        "doWhile",
        "whileTrue",
        "asyncGen",
        "whileTrueAssignFirst",
        "whileTrueReturn",
        "forEver",
        "whileKeyStart",
        "destructuredDoWhile",
        "ifElseKey",
        "asyncGenWhileTrue",
        "forUpdateKey",
        "keyGuardTernary",
        "keyCoalesceArg",
        "forOfItems",
        "continueAfterAssign",
        "tryFinallyAssign",
        "switchPassAllArmsAccept",
        "tryCatchBeforeCallAccept",
        "branchAssignAccept",
        "absentGuardBranchAccept",
        "destructuredVarAccept",
        "labeledContinueAccept",
        "whileLogicalAccept",
        "doWhileAssignTestAccept",
        "logicalArgAccept",
        "innerLoopsAccept",
        "innerLabeledContinueAccept",
        "innerLabeledBreakAccept",
        "nonLoopTryReturnCatchHandoff",
        "switchLoopThrowBeforeAssignAccept",
        "switchLoopContinueAccept",
        "switchLoopReturnAccept",
        "switchLoopDefaultThrowAccept",
        "switchLoopLabeledBreakAccept",
        "reuseResponseVarWhilePre",
        "reuseResponseVarWhile",
        "reuseResponseDoWhileOptional",
        "cappedForReturnKey",
        "cappedForAssignAfterBreakReturnKey",
        "cappedWhileReturnEncodedKey",
        "stateObjectPropDoWhile",
        "stateObjectPropInit",
        "stateObjectPropCappedReturn",
        "stateObjectPropReplayOpsAccept",
        "reuseResponseVarBreakFirstPre",
        "reuseResponseVarDeleteKeyPre",
        "cappedReuseReturnKeyPre",
        "cappedReuseReturnKey",
        "cappedReuseReturnEncodedPre",
        "cappedReuseReturnEncoded",
        "wholeRespWhileAndPre",
        "wholeRespWhileAnd",
        "wholeRespIfNotBreakTernary",
        "wholeRespNullCheckPre",
        "wholeRespNullCheck",
        "wholeRespBoolTypeofInPre",
        "wholeRespBoolTypeofIn",
        "findForOfReturn",
        "findForOfDestructReturn",
        "findArrayFindReturn",
        "findArrayFindNeUndef",
        "findNegContinueReturn",
        "findLetBreakReturn",
        "findDestructItems",
        "findReuseWhileTruePre",
        "findReuseWhileTrue",
        "findReuseForOfWhileTruePre",
        "findReuseForOfWhileTrue",
        "cappedReuseStaleKeyPre",
        "cappedReuseDeleteKeyPre",
    ];
    let accepted_options = [
        "doWhile",
        "whileTrue",
        "asyncGen",
        "constOpts",
        "spreadNested",
        "argEvalOrderAccept",
        "spread",
        "spreadKeep",
        "stateObjectProp",
        "cappedForReturnKey",
        "cappedReuseReturnKeyPre",
        "cappedReuseReturnKey",
        "findArrayFindReturn",
        "findForOfReturn",
    ];
    let shared_drops = [
        "doWhileLogOnly",
        "doWhileBreakFirst",
        "doWhileNeverPassed",
        "doWhileSomeAssign",
        "doWhileSomeArg",
        "whileTrueLogOnly",
        "whileTrueBreakFirst",
        "whileTrueNeverPassed",
        "whileTrueSomeAssign",
        "whileTrueSomeArg",
        "asyncGenLogOnly",
        "asyncGenBreakFirst",
        "asyncGenNeverPassed",
        "asyncGenSomeAssign",
        "asyncGenSomeArg",
    ];
    let extra_drops_direct = [
        "earlyBreak",
        "continueSkip",
        "preBreak",
        "clobber",
        "guardedStop",
        "capturedWrite",
        "deletedKey",
        "caughtContinue",
        "conditionalCall",
        "itemsLengthBreak",
        "evalPresent",
        "switchMissingArmDrop",
        "tryCatchClobberKeyDrop",
        "tryReturnFinallyDrop",
        "branchAssignDrop",
        "destructureAssignClobberDrop",
        "labeledBreakDrop",
        "forOfOverwriteDrop",
        "forUpdateOverwriteDrop",
        "compoundOverwriteDrop",
        "infiniteNoBreakPartialDrop",
        "whileTestResetDrop",
        "innerDoWhileTestDrop",
        "switchCaseTestResetDrop",
        "innerContinueResetDrop",
        "classFieldResetDrop",
        "paramDefaultCaptureDrop",
        "tryAssignedKeyLeakDrop",
        "deleteKeyAliasDrop",
        "reuseResponseVarNoArgPre",
        "reuseResponseVarNoArgDrop",
        "reuseResponseVarBreakFirstDrop",
        "reuseResponseVarDeleteKeyDrop",
        "cappedForDropKey",
        "cappedForNeverPassedDrop",
        "cappedForClobberBeforeReturnDrop",
        "stateObjectPropNeverPassedDrop",
        "stateObjectPropAliasedDrop",
        "stateObjectPropEscapedCallDrop",
        "stateObjectPropParamDrop",
        "stateObjectPropDeletedDrop",
        "stateObjectPropComputedWriteDrop",
        "stateObjectPropObjectShapeDrop",
        "stateObjectPropCapturedWriteDrop",
        "cappedReuseDropKeyPre",
        "cappedReuseDropKey",
        "cappedReuseNoArgDrop",
        "cappedReuseStaleKeyDrop",
        "cappedReuseDeleteKeyDrop",
        "wholeRespEscapeFnPre",
        "wholeRespEscapeFnDrop",
        "wholeRespOrAliasPre",
        "wholeRespOrAliasDrop",
        "wholeRespInvertedTernary",
        "earlyReturnPartialList",
        "earlyReturnPartialListOnHit",
        "earlyBreakPartialList",
        "earlyReturnCount",
        "earlyReturnAllLength",
        "earlyReturnFlagSome",
        "earlyReturnItemsSome",
        "earlyReturnBoolHit",
        "findUnguardedReturn",
        "findCappedBreakReturn",
        "findKeyNotPassed",
        "findStaleKey",
        "findStraightLineNoLoop",
    ];
    let extra_drops_options = [
        "overwritten",
        "mutateConstOpts",
        "methodOverrideDrop",
        "tryCatchMutateOptsDrop",
        "capturedOptionsMutateDrop",
        "capturedOptionsDeleteDrop",
        "argEvalOrderDrop",
        "destructureMemberTargetDrop",
        "forOfMemberTargetDrop",
        "memberUpdateDrop",
        "aliasMutateDrop",
        "spreadOverrideDrop",
        "stateObjectPropNeverPassedDrop",
        "cappedForDropKey",
    ];
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "dynamodb_helper_loop_matrix",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            for policy in policies {
                let result = &mut reports[policy];
                assert_eq!(result["exitCode"], 1);
                let mut loop_advice = 0;
                let mut retry_findings = 0;
                let mut outcomes = std::collections::BTreeMap::new();
                for category in ["rules", "advisories"] {
                    for finding in result["report"][category].as_array().unwrap() {
                        if finding["target"] == "per-row-read" {
                            assert_eq!(category, "advisories");
                            loop_advice += 1;
                            continue;
                        }
                        let line = finding["sourceLine"].as_str().unwrap();
                        let (_, site) = line.split_once("// ").unwrap();
                        let target = finding["target"].as_str().unwrap();
                        if target == "unbounded-retry-loop" {
                            assert!(
                                matches!(
                                    site,
                                    "caughtContinue Direct"
                                        | "tryCatchBeforeCallAccept Direct"
                                        | "tryCatchClobberKeyDrop Direct"
                                        | "tryCatchMutateOptsDrop Options"
                                ),
                                "unexpected retry finding at {site}"
                            );
                            assert_eq!(category, "rules");
                            retry_findings += 1;
                            continue;
                        }
                        assert!(
                            outcomes
                                .insert(site.to_owned(), format!("{category}/{target}"))
                                .is_none(),
                            "duplicate finding at {site} ({policy})"
                        );
                    }
                }
                assert_eq!(retry_findings, 4, "{policy}");
                // 4 try/catch loops emit retry findings (not per-row-read),
                // 20 call sites sit outside loops, and 2 loops call page() twice.
                let expected_advice = accepted_direct.len()
                    + accepted_options.len()
                    + 1
                    + shared_drops.len() * 2
                    + extra_drops_direct.len()
                    + extra_drops_options.len()
                    - 4
                    - 20
                    + 2;
                assert_eq!(loop_advice, expected_advice, "{policy}");
                let mut expected = std::collections::BTreeMap::from([(
                    "directLoop Direct".to_owned(),
                    "rules/unbounded-paginator".to_owned(),
                )]);
                let drop = "rules/dropped-continuation-token";
                for (forms, style) in [
                    (shared_drops.as_slice(), "Direct"),
                    (shared_drops.as_slice(), "Options"),
                    (extra_drops_direct.as_slice(), "Direct"),
                    (extra_drops_options.as_slice(), "Options"),
                ] {
                    expected.extend(
                        forms
                            .iter()
                            .map(|f| (format!("{f} {style}"), drop.to_owned())),
                    );
                }
                if policy != "ignore" {
                    let cat = if policy == "report" {
                        "rules"
                    } else {
                        "advisories"
                    };
                    for (forms, style) in [
                        (accepted_direct.as_slice(), "Direct"),
                        (accepted_options.as_slice(), "Options"),
                    ] {
                        expected.extend(
                            forms
                                .iter()
                                .map(|f| (format!("{f} {style}"), format!("{cat}/unanalyzable"))),
                        );
                    }
                }
                assert_eq!(outcomes, expected, "{policy}");
                *result = serde_json::json!(outcomes);
            }
        },
    );
}
