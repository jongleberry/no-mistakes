use super::{cyclonedx, generation_hint, npm_query, yarn_table};
use crate::codebase::rules::dependency_license_policy::options::LicenseInputFormat;

#[test]
fn generation_hints_cover_all_formats() {
    assert!(generation_hint(LicenseInputFormat::NpmQuery, "l.json").contains("npm query"));
    assert!(generation_hint(LicenseInputFormat::YarnTable, "l.ndjson").contains("yarn licenses"));
    assert!(generation_hint(LicenseInputFormat::Cyclonedx, "bom.json").contains("CycloneDX"));
}

#[test]
fn npm_query_rejects_malformed_inputs_and_handles_single_legacy_license() {
    assert!(npm_query::parse("{", "l.json").is_err());
    assert!(npm_query::parse("[1]", "l.json").is_err());
    assert!(npm_query::parse("[{}]", "l.json").is_err());
    assert!(npm_query::parse(r#"[{"name":"a","version":1,"license":"MIT"}]"#, "l.json").is_err());
    let parsed = npm_query::parse(
        r#"[{"name":"one","licenses":[{"type":"MIT"}]},{"name":"two","license":42},{"name":"mixed","licenses":[{"type":"MIT"},{}]},{"name":"empty","licenses":[]}]"#,
        "l.json",
    )
    .unwrap();
    assert_eq!(parsed[0].raw_license, "MIT");
    assert_eq!(parsed[1].raw_license, "");
    assert_eq!(parsed[2].raw_license, "MIT");
    assert_eq!(parsed[3].raw_license, "");
    assert_eq!(parsed[4].raw_license, "");
}

#[test]
fn yarn_table_validates_ndjson_records_and_edge_cases() {
    for bad in [
        "not-json",
        "{}",
        r#"{"type":"unknown"}"#,
        r#"{"type":"info","data":"ok"}"#,
        r#"{"type":"table","data":1}"#,
        r#"{"type":"table","data":{}}"#,
        r#"{"type":"table","data":{"head":[]}}"#,
        r#"{"type":"table","data":{"head":["license"],"body":[]}}"#,
        r#"{"type":"table","data":{"head":["name"],"body":[]}}"#,
        r#"{"type":"table","data":{"head":["name","license"],"body":[1]}}"#,
        r#"{"type":"table","data":{"head":["name","license"],"body":[["","GPL-3.0-only"]]}}"#,
        r#"{"type":"table","data":{"head":["name","license"],"body":[["   ","GPL-3.0-only"]]}}"#,
        r#"{"type":"table","data":{"head":["name","license"],"body":[[123,"GPL-3.0-only"]]}}"#,
        r#"{"type":"table","data":{"head":["name","license"],"body":[[]]}}"#,
        r#"{"type":"table","data":{"head":["name","version","license"],"body":[["a",1,"MIT"]]}}"#,
    ] {
        assert!(yarn_table::parse(bad).is_err(), "{bad}");
    }
    let ok = yarn_table::parse(
        "\n// comment\n{\"type\":\"table\",\"data\":{\"head\":[\"name\",\"license\"],\"body\":[[\"bare-pkg\",\"ISC\"]]}}\n",
    )
    .unwrap();
    assert_eq!(ok.len(), 1);
    assert_eq!(ok[0].name, "bare-pkg");
    assert!(ok[0].versions.is_empty());
}

#[test]
fn cyclonedx_validates_bom_schema_and_license_entries() {
    for bad in [
        "{",
        "[]",
        r#"{"bomFormat":"CycloneDX"}"#,
        r#"{"bomFormat":"CycloneDX","components":[1]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","licenses":"bad"}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","licenses":[1]}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","components":"bad"}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","components":[1]}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","version":1}]}"#,
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","group":1}]}"#,
    ] {
        assert!(cyclonedx::parse(bad).is_err(), "{bad}");
    }
    let ok = cyclonedx::parse(
        r#"{"bomFormat":"CycloneDX","components":[{"name":"a","licenses":[{"license":{"name":"  "}}]}]}"#,
    )
    .unwrap();
    assert_eq!(ok.len(), 1);
    assert_eq!(ok[0].raw_license, "");

    let nested = cyclonedx::parse(
        r#"{"bomFormat":"CycloneDX","components":[{"name":"parent","licenses":[{"license":{"id":"MIT"}},{}],"components":[{"name":"child","licenses":[{"license":{"id":"MIT"}},{"license":{"id":"Apache-2.0"}},{}]}]}]}"#,
    )
    .unwrap();
    let summary: Vec<(&str, &str)> = nested
        .iter()
        .map(|e| (e.name.as_str(), e.raw_license.as_str()))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("parent", "MIT"),
            ("parent", ""),
            ("child", "MIT AND Apache-2.0"),
            ("child", ""),
        ]
    );
}
