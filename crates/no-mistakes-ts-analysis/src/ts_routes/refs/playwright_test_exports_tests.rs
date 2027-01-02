use super::*;

#[test]
fn records_playwright_test_export_provenance_and_ignores_fake_helpers() {
    let source = super::tests::route_fixture_source("playwright-test-exports.ts");
    let facts = extract_route_ref_facts(&source, "playwright-test-exports.ts");
    assert_eq!(
        facts.playwright.test_exports,
        vec![
            PlaywrightTestExport {
                exported: "extended".into(),
                origin: PlaywrightTestOrigin::Playwright,
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "importedExtended".into(),
                origin: PlaywrightTestOrigin::Imported {
                    source: "./pw-reexport".into(),
                    imported: "test".into(),
                },
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "aliasedImported".into(),
                origin: PlaywrightTestOrigin::Imported {
                    source: "./pw-reexport".into(),
                    imported: "test".into(),
                },
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "merged".into(),
                origin: PlaywrightTestOrigin::Playwright,
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "pwNsTest".into(),
                origin: PlaywrightTestOrigin::Playwright,
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "localNsTest".into(),
                origin: PlaywrightTestOrigin::Imported {
                    source: "./pw-ns".into(),
                    imported: "test".into(),
                },
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "reexportedTest".into(),
                origin: PlaywrightTestOrigin::Playwright,
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "localTest".into(),
                origin: PlaywrightTestOrigin::Imported {
                    source: "./pw-reexport".into(),
                    imported: "test".into(),
                },
                fixtures: vec![],
            },
            PlaywrightTestExport {
                exported: "test".into(),
                origin: PlaywrightTestOrigin::Playwright,
                fixtures: vec![],
            },
        ]
    );
    assert_eq!(facts.playwright.star_reexports, vec!["./pw-shared"]);

    let fake = super::tests::route_fixture_source("playwright-fake-test.ts");
    let fake_facts = extract_route_ref_facts(&fake, "playwright-fake-test.ts");
    assert!(fake_facts.playwright.test_exports.is_empty());
    assert!(fake_facts.playwright.star_reexports.is_empty());
}
