// no-mistakes-disable-file test-correspondence: covers components/script.rs adjacent script boundary handling
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn adjacent_component_scripts_keep_both_imports_and_offsets() {
    use super::super::components;
    use crate::codebase::queries::importers::{run_json, ImportersArgs};

    for (name, src) in [
        (
            "VueAdjacent.vue",
            r#"<script>import { a } from "./a"</script><script setup>import { b } from "./b"</script>"#,
        ),
        (
            "VueComment.vue",
            r#"<script>import { a } from "./a" // c</script><script setup>import { b } from "./b"</script>"#,
        ),
        (
            "SvelteComment.svelte",
            r#"<script context="module">import { a } from "./a" // c</script><script>import { b } from "./b"</script>"#,
        ),
        (
            "AstroComment.astro",
            r#"<script>import { a } from "./a" // c</script><script>import { b } from "./b"</script>"#,
        ),
    ] {
        let proj = components::script(Path::new(name), src).expect("script projection");
        assert!(proj.gap.is_none(), "{name}: {:?}", proj.gap);
        assert_eq!(proj.text.len(), src.len(), "{name}: byte length changed");
        assert_eq!(
            proj.text.bytes().filter(|&b| b == b'\n').count(),
            src.bytes().filter(|&b| b == b'\n').count(),
            "{name}: line count changed"
        );
        let a_pos = src.find("import { a }").unwrap();
        let b_pos = src.find("import { b }").unwrap();
        assert_eq!(proj.text.find("import { a }"), Some(a_pos), "{name}");
        assert_eq!(proj.text.find("import { b }"), Some(b_pos), "{name}");
    }

    let root = fixture_root("component-adjacent-scripts");
    for target in ["a.ts", "b.ts"] {
        let json = run_json(ImportersArgs {
            file: PathBuf::from(target),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: true,
        })
        .expect("importers run_json");
        let report: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(report["partial"], false, "{target}: {report}");
        let importers: Vec<&str> = report["directImporters"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        for expected in [
            "AstroComment.astro",
            "SvelteComment.svelte",
            "VueAdjacent.vue",
            "VueComment.vue",
        ] {
            assert!(
                importers.contains(&expected),
                "{target}: missing {expected} in {report}"
            );
        }
    }
}
