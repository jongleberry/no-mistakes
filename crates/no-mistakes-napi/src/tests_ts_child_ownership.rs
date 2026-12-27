use super::dependents_json_impl;
use super::queries::{
    call_sites_json_impl, dead_exports_json_impl, exports_of_json_impl, importers_json_impl,
    resolve_check_json_impl,
};
use super::tests_ts_resolution_symbols::call_json;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn nested_base_url_respects_child_ownership() {
    let caller = "app/e2e/dive.ts";
    let shared = "lib/coral.ts";
    let local = "app/e2e/reef/coral.ts";
    let decoy = "app/src/@lib/coral.ts";
    for (fixture, source, resolved, targets) in [
        ("coral-root", caller, Some(shared), vec![shared]),
        (
            "coral-deep",
            "app/tools/spec/e2e/dive.ts",
            Some(shared),
            vec![shared, decoy],
        ),
        ("coral-own", caller, Some(local), vec![local, shared, decoy]),
        ("coral-plain", caller, None, vec![shared, decoy]),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers")
            .join(fixture);
        let check = call_json(resolve_check_json_impl, json!({"root":root,"file":source}));
        let import = &check["imports"][0];
        assert_eq!(import["resolved"], json!(resolved), "{fixture}");
        assert_eq!(
            import["status"],
            if resolved.is_some() {
                "resolved"
            } else {
                "external"
            }
        );
        for target in targets {
            let used = resolved == Some(target);
            let expected = json!(used.then_some(source).into_iter().collect::<Vec<_>>());
            let input = json!({"root":root,"file":target});
            let readers = call_json(importers_json_impl, input.clone());
            let exports = call_json(exports_of_json_impl, input.clone());
            let dead = call_json(dead_exports_json_impl, input);
            let calls = call_json(
                call_sites_json_impl,
                json!({"root":root,"file":target,"exportName":"coral"}),
            );
            let graph = call_json(
                dependents_json_impl,
                json!({"root":root,"files":[target],"depth":1}),
            );
            for report in [&readers, &exports, &dead, &calls] {
                assert_eq!(report["partial"], false, "{fixture} {target}");
            }
            assert_eq!(readers["directImporters"], expected, "{fixture} {target}");
            assert_eq!(
                exports["exports"][0]["importers"], expected,
                "{fixture} {target}"
            );
            assert_eq!(dead["anyDead"], !used, "{fixture} {target}");
            let paths = graph["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| &row["path"])
                .collect::<Vec<_>>();
            assert_eq!(json!(paths), expected, "{fixture} {target}");
            // The original reproduction reads a constant instead of calling it.
            let sites = calls["callSites"].as_array().unwrap();
            let expect_call = used && fixture != "coral-root";
            assert_eq!(sites.len(), usize::from(expect_call), "{fixture} {target}");
            if expect_call {
                assert_eq!(sites[0]["file"], source);
            }
        }
    }
}
