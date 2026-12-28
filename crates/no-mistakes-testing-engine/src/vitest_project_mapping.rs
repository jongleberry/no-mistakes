use serde::Deserialize;

const DEFAULT_TEST_EXTENSIONS: &[&str] = &[
    ".test.mts",
    ".test.mtsx",
    ".test.cts",
    ".test.ctsx",
    ".test.ts",
    ".test.tsx",
    ".test.mjs",
    ".test.mjsx",
    ".test.cjs",
    ".test.cjsx",
    ".test.js",
    ".test.jsx",
    ".spec.mts",
    ".spec.mtsx",
    ".spec.cts",
    ".spec.ctsx",
    ".spec.ts",
    ".spec.tsx",
    ".spec.mjs",
    ".spec.mjsx",
    ".spec.cjs",
    ".spec.cjsx",
    ".spec.js",
    ".spec.jsx",
];
const DEFAULT_TEST_DIR_EXTENSIONS: &[&str] = &[
    ".mts", ".mtsx", ".cts", ".ctsx", ".ts", ".tsx", ".mjs", ".mjsx", ".cjs", ".cjsx", ".js",
    ".jsx",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub scopes: Vec<String>,
    pub test_extensions: Vec<String>,
    pub explicit_projects_only: bool,
}

/// Keep import analysis within the rule's test-name policy.
pub fn test_candidate(opts: &Options) -> impl Fn(&str) -> bool + '_ {
    let extensions = test_extensions(opts);
    move |rel| is_test_file(rel, &extensions, opts.test_extensions.is_empty())
}

pub fn test_extensions(opts: &Options) -> Vec<&str> {
    if opts.test_extensions.is_empty() {
        DEFAULT_TEST_EXTENSIONS.to_vec()
    } else {
        opts.test_extensions.iter().map(String::as_str).collect()
    }
}

pub fn has_test_name(rel: &str, test_extensions: &[&str]) -> bool {
    test_extensions
        .iter()
        .any(|extension| rel.ends_with(extension))
}

pub fn is_test_file(rel: &str, test_extensions: &[&str], default_extensions: bool) -> bool {
    has_test_name(rel, test_extensions)
        || (default_extensions
            && (rel.starts_with("__tests__/") || rel.contains("/__tests__/"))
            && DEFAULT_TEST_DIR_EXTENSIONS
                .iter()
                .any(|extension| rel.ends_with(extension)))
}
