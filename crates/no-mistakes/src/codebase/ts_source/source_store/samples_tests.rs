use super::*;
use crate::codebase::ts_source::FileInventory;
use crate::config::v2::schema::FilesystemConfig;
use std::path::Path;

#[test]
fn projected_sample_defers_the_packed_payload_until_an_accepting_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/source-policy/sample")
        .canonicalize()
        .unwrap();
    let packed = root.join("packed.js");
    let normal = root.join("normal.js");
    assert_eq!(sample(&packed).unwrap().len(), SAMPLE);
    let raw = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        std::slice::from_ref(&packed),
    ))));
    let filtered = raw.projection();
    filtered
        .configure_reads(
            &root,
            &FilesystemConfig {
                skip_minified: true,
                max_file_size: Some(0),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(filtered
        .read_path(&packed)
        .unwrap_err()
        .to_string()
        .contains("skipMinified"));
    assert_eq!(raw.physical_read_count(), 0);
    let unrestricted = raw.projection();
    let complete = unrestricted.read_path(&packed).unwrap();
    assert_eq!(
        &*complete,
        include_str!(
            "../../../../../../test-cases/codebase-analysis/source-policy/sample/packed.js"
        )
    );
    assert_eq!(raw.physical_read_count(), 1);
    assert!(Arc::ptr_eq(
        &filtered.read_path(&normal).unwrap(),
        &unrestricted.read_path(&normal).unwrap()
    ));
    let mut later = raw.projection();
    later.inherit_policy(&filtered);
    assert!(later.read_path(&packed).is_err());
    assert!(later.read_path(&normal).is_ok());
}

#[test]
fn jvm_sources_respect_the_byte_limit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture")
        .canonicalize()
        .unwrap();
    for file in [
        "java/Pricing.java",
        "kotlin/Pricing.kt",
        "kotlin/Script.kts",
    ] {
        let path = root.join(file);
        let size = std::fs::metadata(&path).unwrap().len();
        let read = |limit| {
            let store = SourceStore::new(Arc::new(FileInventory::from_paths(
                std::slice::from_ref(&path),
            )));
            store
                .configure_reads(
                    &root,
                    &FilesystemConfig {
                        max_file_size: Some(limit),
                        ..Default::default()
                    },
                )
                .unwrap();
            store.read_path(&path)
        };
        assert!(read(size - 1)
            .unwrap_err()
            .to_string()
            .contains("maxFileSize"));
        assert_eq!(read(size).unwrap().len() as u64, size);
        assert_eq!(read(0).unwrap().len() as u64, size);
    }
}
