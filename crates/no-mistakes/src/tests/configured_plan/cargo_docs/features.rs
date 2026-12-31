use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustPackageMeta;

pub(super) fn active(meta: &RustPackageMeta) -> Vec<String> {
    let host = meta.proc_macro;
    meta.features
        .active
        .iter()
        .chain(meta.features.host.iter().filter(move |_| host))
        .chain(meta.features.required("--lib", &meta.name).iter())
        .filter(|feature| {
            !meta.features.defaults.contains(*feature)
                && !feature.starts_with("dep:")
                && !feature.contains('/')
        })
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}
