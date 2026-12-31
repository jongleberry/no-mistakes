const DEFAULT_EXTENSIONS: &[&str] = &[
    "js", "jsx", "ts", "tsx", "mjs", "mjsx", "mts", "mtsx", "cjs", "cjsx", "cts", "ctsx",
];

// Preserve includeSource matches appended to the defaults. Only the analyzer's
// directory fallback is absent from Vitest's runtime collection.
pub(super) fn runtime_defaults(include: &[String]) -> Vec<String> {
    include
        .iter()
        .filter(|glob| !glob.starts_with("**/__tests__/"))
        .cloned()
        .collect()
}

pub(crate) fn default_include() -> Vec<String> {
    let mut include = Vec::with_capacity(DEFAULT_EXTENSIONS.len() * 3);
    for ext in DEFAULT_EXTENSIONS {
        include.push(format!("**/*.test.{ext}"));
        include.push(format!("**/*.spec.{ext}"));
        include.push(format!("**/__tests__/**/*.{ext}"));
    }
    include
}

fn combine_lists<T>(left: Option<Vec<T>>, right: Option<Vec<T>>) -> Option<Vec<T>> {
    match (left, right) {
        (Some(mut left), Some(right)) => {
            left.extend(right);
            Some(left)
        }
        (left, right) => left.or(right),
    }
}
