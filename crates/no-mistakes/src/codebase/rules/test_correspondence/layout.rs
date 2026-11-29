use super::options::{configured, Language, Options};
use std::path::{Path, PathBuf};

const JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const JS_TEST_NAMES: &[&str] = &[
    "*.test.ts", "*.spec.ts", "*.test.tsx", "*.spec.tsx", "*.test.mts", "*.spec.mts",
    "*.test.cts", "*.spec.cts", "*.test.js", "*.spec.js", "*.test.jsx", "*.spec.jsx",
    "*.test.mjs", "*.spec.mjs", "*.test.cjs", "*.spec.cjs",
];

pub(super) struct Layout<'a> {
    pub(super) options: &'a Options,
    patterns: Vec<&'a str>,
    directories: Vec<&'a str>,
    source_directories: Vec<&'a str>,
    extensions: &'static [&'static str],
    integration_directories: Vec<&'a str>,
}

pub(super) struct TestLocation {
    pub(super) integration: bool,
    pub(super) expected: Vec<PathBuf>,
    pub(super) attached_sources: Vec<PathBuf>,
    pub(super) rust_child: bool,
}

impl<'a> Layout<'a> {
    pub(super) fn new(options: &'a Options) -> Self {
        let profile = options.language.frontend();
        let (extensions, patterns, directories, source_directories, integration_directories): (&[_], &[_], &[_], &[_], &[_]) =
            match options.language {
                Language::TypeScript => (JS_EXTENSIONS, JS_TEST_NAMES, &["__tests__"], &["src"], &[]),
                Language::Rust => (&["rs"], &["*_tests.rs"], &["tests"], &["src"], &["tests"]),
                _ => {
                    let profile = profile.expect("each language defines a correspondence profile");
                    (profile.extensions, profile.patterns, profile.directories, profile.sources, &[])
                }
            };
        Self {
            options,
            patterns: configured(&options.test_name_patterns, patterns),
            directories: configured(&options.test_directories, directories),
            source_directories: configured(&options.source_directories, source_directories),
            extensions,
            integration_directories: configured(&options.integration_directories, integration_directories),
        }
    }

    pub(super) fn inline_module(&self, name: &str) -> bool {
        self.options.language == Language::Rust
            && self.options.inline_test_modules.as_ref().map_or(name == "tests", |modules| {
                modules.iter().any(|module| module == name)
            })
    }

    pub(super) fn handles(&self, path: &Path) -> bool {
        let extension = path.extension().and_then(|extension| extension.to_str());
        extension.is_some_and(|extension| self.extensions.contains(&extension))
            && !(self.options.language == Language::TypeScript
                && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
                    [".d.ts", ".d.mts", ".d.cts"].iter().any(|suffix| name.ends_with(suffix))
                }))
    }

    pub(super) fn test_location(&self, file: &Path, package: &Path, explicit_test: bool, project_source: Option<&Path>) -> Option<TestLocation> {
        let name = file.file_name()?.to_str()?;
        let directory = file.parent()?;
        let project_directory = project_source.and_then(|source| {
            Some(source.join(directory.strip_prefix(package).ok()?))
        });
        let integration = explicit_test || self.integration_relative(file, package).is_some();
        let mirrored = self.mirrored_source_dirs(package, directory);
        let mut named = self.test_stems(name).peekable();
        let has_named = named.peek().is_some();
        let rust_parent = if self.options.language == Language::Rust {
            let is_test_module = |name: &std::ffi::OsStr| self.directories.iter().any(|dir| name == *dir);
            if file.file_stem().is_some_and(is_test_module) {
                Some(directory)
            } else if name == "mod.rs" {
                self.directories.iter().find_map(|marker| {
                    let marker = Path::new(marker);
                    if directory.ends_with(marker) {
                        directory.ancestors().nth(marker.components().count())
                    } else {
                        None
                    }
                })
            } else {
                None
            }
        } else {
            None
        };
        if !integration && !has_named && rust_parent.is_none()
            && (self.options.language == Language::TypeScript || (mirrored.is_empty() && project_directory.is_none())) {
            return None;
        }
        let mut expected = Vec::new();
        let fallback = if has_named { None } else { file.file_stem().and_then(|stem| stem.to_str()) };
        let source_dirs = if mirrored.is_empty() {
            vec![directory]
        } else {
            mirrored.iter().map(PathBuf::as_path).collect()
        };
        for stem in named.chain(fallback) {
            let stems = std::iter::once(stem).chain(
                self.options.stem_suffixes_to_strip.iter().flatten().filter_map(|suffix| {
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
        Some(TestLocation { integration, expected, attached_sources, rust_child: rust_parent.is_some() })
    }

    pub(super) fn is_ts_test_support(&self, file: &Path, package: &Path) -> bool {
        self.options.language == Language::TypeScript && self.integration_relative(file, package).is_none()
            && file.file_name().and_then(|name| name.to_str()).is_some_and(|name| self.test_stems(name).next().is_none())
            && file.parent().is_some_and(|directory| {
                self.directories.iter().any(|marker| {
                    remove_directory(package, directory, Path::new(marker)).is_some()
                })
            })
    }

    fn test_stems<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'n str> + 'n {
        self.patterns.iter().filter_map(move |pattern| {
            let (prefix, suffix) = pattern.split_once('*')?;
            name.strip_prefix(prefix)?.strip_suffix(suffix).filter(|stem| !stem.is_empty())
        })
    }

    fn mirrored_source_dirs(
        &self,
        package: &Path,
        directory: &Path,
    ) -> Vec<PathBuf> {
        let mut dirs: Vec<_> = self
            .directories
            .iter()
            .filter_map(|dir| remove_directory(package, directory, Path::new(dir)))
            .collect();
        let relatives: Vec<_> = dirs
            .iter()
            .filter_map(|dir| dir.strip_prefix(package).ok())
            .map(Path::to_path_buf)
            .collect();
        for relative in &relatives {
            for source in &self.source_directories {
                let source_root = package.join(source);
                dirs.push(source_root.join(relative));
                if matches!(self.options.language, Language::Swift | Language::Csharp) {
                    if let Some(adjusted) = source_target(relative) {
                        dirs.push(source_root.join(adjusted));
                    }
                }
            }
        }
        dirs
    }

    pub(super) fn auxiliary_integration(&self, file: &Path, package: &Path, explicit_test: bool) -> bool {
        self.options.language == Language::Rust && !explicit_test
            && self.integration_relative(file, package).is_some_and(|relative| {
                let depth = relative.components().count();
                depth > 1 && !(depth == 2 && relative.ends_with("main.rs"))
            })
    }

    fn integration_relative<'p>(&self, file: &'p Path, package: &Path) -> Option<&'p Path> {
        self.integration_directories.iter().find_map(|dir| file.strip_prefix(package.join(dir)).ok())
    }

    fn add_sources(&self, directory: &Path, stem: &str, expected: &mut Vec<PathBuf>) {
        for ext in self.extensions {
            expected.push(directory.join(format!("{stem}.{ext}")));
            if self.options.language == Language::TypeScript {
                expected.push(directory.join(stem).join(format!("index.{ext}")));
            }
        }
        if self.options.language == Language::Rust {
            expected.push(directory.join(stem).join("mod.rs"));
        }
    }
}

fn remove_directory(package: &Path, directory: &Path, marker: &Path) -> Option<PathBuf> {
    let relative = directory.strip_prefix(package).ok()?;
    for ancestor in relative.ancestors() {
        if ancestor.ends_with(marker) {
            let mut base = ancestor.to_path_buf();
            for _ in marker.components() {
                base.pop();
            }
            return Some(package.join(base).join(relative.strip_prefix(ancestor).ok()?));
        }
    }
    None
}

fn source_target(relative: &Path) -> Option<PathBuf> {
    let target = relative.iter().next()?.to_str()?;
    let stem = target.strip_suffix(".Tests").or_else(|| target.strip_suffix("Tests"))
        .filter(|stem| !stem.is_empty())?;
    Some(Path::new(stem).join(relative.strip_prefix(target).ok()?))
}
