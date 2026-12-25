use super::options::{Language, Options};
use std::path::{Path, PathBuf};

mod paths;
mod suggested;
use paths::configured;

const JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const JS_TEST_NAMES: &[&str] = &[
    "*.test.ts",
    "*.spec.ts",
    "*.test.tsx",
    "*.spec.tsx",
    "*.test.mts",
    "*.spec.mts",
    "*.test.cts",
    "*.spec.cts",
    "*.test.js",
    "*.spec.js",
    "*.test.jsx",
    "*.spec.jsx",
    "*.test.mjs",
    "*.spec.mjs",
    "*.test.cjs",
    "*.spec.cjs",
];

pub struct Layout<'a> {
    pub options: &'a Options,
    patterns: Vec<&'a str>,
    directories: Vec<&'a str>,
    source_directories: Vec<&'a str>,
    extensions: &'static [&'static str],
    integration_directories: Vec<&'a str>,
}

pub struct TestLocation {
    pub integration: bool,
    pub expected: Vec<PathBuf>,
    pub attached_sources: Vec<PathBuf>,
    pub rust_child: bool,
}

impl<'a> Layout<'a> {
    pub fn new(options: &'a Options) -> Self {
        let profile = options.language.frontend_layout();
        let (extensions, patterns, directories, source_directories, integration_directories): (
            &[_],
            &[_],
            &[_],
            &[_],
            &[_],
        ) = match options.language {
            Language::TypeScript => (JS_EXTENSIONS, JS_TEST_NAMES, &["__tests__"], &["src"], &[]),
            Language::Rust => (&["rs"], &["*_tests.rs"], &["tests"], &["src"], &["tests"]),
            _ => {
                let profile = profile.expect("each language defines a correspondence profile");
                (
                    profile.extensions,
                    profile.patterns,
                    profile.directories,
                    profile.sources,
                    &[],
                )
            }
        };
        Self {
            options,
            patterns: configured(&options.test_name_patterns, patterns),
            directories: configured(&options.test_directories, directories),
            source_directories: configured(&options.source_directories, source_directories),
            extensions,
            integration_directories: configured(
                &options.integration_directories,
                integration_directories,
            ),
        }
    }

    pub fn inline_module(&self, name: &str) -> bool {
        self.options.language == Language::Rust
            && self
                .options
                .inline_test_modules
                .as_ref()
                .map_or(name == "tests", |modules| {
                    modules.iter().any(|module| module == name)
                })
    }

    pub fn handles(&self, path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let extension = path.extension().and_then(|extension| extension.to_str());
        let bootstrap = self.options.language.bootstrap_files().contains(&name);
        let declaration = self.options.language == Language::TypeScript
            && [".d.ts", ".d.mts", ".d.cts"]
                .iter()
                .any(|suffix| name.ends_with(suffix));
        extension.is_some_and(|extension| self.extensions.contains(&extension))
            && !bootstrap
            && !declaration
    }

    pub fn test_location(
        &self,
        file: &Path,
        package: &Path,
        explicit_test: bool,
        test_only_module: bool,
        project_source: Option<&Path>,
    ) -> Option<TestLocation> {
        let name = file.file_name()?.to_str()?;
        let directory = file.parent()?;
        let project_directory = project_source
            .and_then(|source| Some(source.join(directory.strip_prefix(package).ok()?)));
        let integration = explicit_test || self.integration_relative(file, package).is_some();
        let mut named = self.test_stems(name).peekable();
        let has_named = named.peek().is_some();
        let known_test = integration || has_named || test_only_module;
        let mirrored = self.mirrored_source_dirs(package, directory, known_test);
        let rust_parent = self.rust_test_owner_dir(file, directory, name, test_only_module);
        if !integration
            && !has_named
            && rust_parent.is_none()
            && (mirrored.is_empty() || self.options.language != Language::Rust)
        {
            return None;
        }
        let mut expected = Vec::new();
        let fallback = if has_named {
            None
        } else {
            file.file_stem().and_then(|stem| stem.to_str())
        };
        let source_dirs = if mirrored.is_empty() {
            vec![directory]
        } else if has_named && self.options.language == Language::Rust {
            std::iter::once(directory)
                .chain(mirrored.iter().map(PathBuf::as_path))
                .collect()
        } else {
            mirrored.iter().map(PathBuf::as_path).collect()
        };
        for stem in named.chain(fallback) {
            let stems = std::iter::once(stem).chain(
                self.options
                    .stem_suffixes_to_strip
                    .iter()
                    .flatten()
                    .filter_map(|suffix| {
                        stem.strip_suffix(suffix).filter(|value| !value.is_empty())
                    }),
            );
            for stem in stems {
                for source_directory in &source_dirs {
                    self.add_sources(source_directory, stem, &mut expected);
                }
                if let Some(source) = &project_directory {
                    self.add_sources(source, stem, &mut expected);
                }
            }
        }
        let mut attached_sources = Vec::new();
        if self.options.language == Language::Rust && !integration {
            if let Some(owner_dir) = rust_parent.or(has_named.then_some(directory)) {
                if let Some(parent_stem) = owner_dir.file_name().and_then(|name| name.to_str()) {
                    self.add_sources(owner_dir.parent()?, parent_stem, &mut attached_sources);
                }
                attached_sources.extend([owner_dir.join("lib.rs"), owner_dir.join("main.rs")]);
            }
        }
        expected.retain(|path| path != file);
        Some(TestLocation {
            integration,
            expected,
            attached_sources,
            rust_child: rust_parent.is_some(),
        })
    }

    pub(super) fn test_stems<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'n str> + 'n {
        self.patterns.iter().filter_map(move |pattern| {
            let (prefix, suffix) = pattern.split_once('*')?;
            name.strip_prefix(prefix)?
                .strip_suffix(suffix)
                .filter(|stem| !stem.is_empty())
        })
    }
}
