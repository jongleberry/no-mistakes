use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustPackageMeta;

pub(super) fn active(meta: &RustPackageMeta) -> Vec<String> {
    meta.features
        .active_non_default(meta.proc_macro)
        .chain(meta.features.required("--lib", &meta.name).iter())
        .filter(|feature| !feature.starts_with("dep:") && !feature.contains('/'))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}
