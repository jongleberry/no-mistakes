use crate::codebase::ts_resolver::normalize_path;
use crate::playwright::playwright_config::{load_selected, UnresolvedProjects};
use std::path::Path;

fn fixture_root() -> std::path::PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/playwright-selection-spreads/fixture",
        ),
    )
}

#[test]
fn selection_spreads_keep_proved_literals_and_reject_opaque_overrides() {
    let root = fixture_root();
    let load = |file: &str| load_selected(&root, &[file.into()], None, None, None);
    for file in [
        "safe-conditional.config.ts",
        "safe-null.config.ts",
        "safe-method.config.ts",
    ] {
        let config = load(file).unwrap();
        assert_eq!(config.projects.len(), 1, "{file}");
        assert_eq!(config.projects[0].name.as_deref(), Some("kept"), "{file}");
        assert_eq!(config.projects[0].test_dir, "kept", "{file}");
    }
    for file in [
        "getter-spread.config.ts",
        "selection-key.config.ts",
        "non-static-test.config.ts",
        "logical-or.config.ts",
        "spread-binding.config.ts",
        "shadowed-undefined.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}
