use super::{ApplicationCheck, NodeId, Path, PathBuf, Result, RULE_ID};
use no_mistakes_core::codebase::swift::is_swift_manifest_file;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub(super) struct Language {
    pub(super) name: &'static str,
    extension: &'static str,
    setting: &'static str,
}

impl Language {
    pub(super) fn configured(input: &ApplicationCheck<'_>) -> Result<Self> {
        let tests = &input.config.tests;
        if input.options.csharp {
            if tests.dotnet.projects.is_empty() && tests.dotnet.solutions.is_empty() {
                anyhow::bail!("{RULE_ID}: configure tests.dotnet.projects or tests.dotnet.solutions to resolve C# calls");
            }
            Ok(Self {
                name: "C#",
                extension: "cs",
                setting: "tests.dotnet.projects or tests.dotnet.solutions",
            })
        } else if input.options.swift {
            if tests.swift.packages.is_empty() {
                anyhow::bail!("{RULE_ID}: configure tests.swift.packages to resolve Swift calls");
            }
            Ok(Self {
                name: "Swift",
                extension: "swift",
                setting: "tests.swift.packages",
            })
        } else {
            if tests.rust.packages.is_empty() {
                anyhow::bail!("{RULE_ID}: configure tests.rust.packages to resolve Rust calls");
            }
            Ok(Self {
                name: "Rust",
                extension: "rs",
                setting: "tests.rust.packages",
            })
        }
    }

    pub(super) fn matches(&self, path: &Path) -> bool {
        path.extension().is_some_and(|ext| ext == self.extension)
            && (self.extension != "swift" || !is_swift_manifest_file(path))
    }
    pub(super) fn validate_roots(
        &self,
        input: &ApplicationCheck<'_>,
        files: &[PathBuf],
        nodes: &[NodeId],
    ) -> Result<()> {
        use super::super::config::Root;
        let (language, setting) = (self.name, self.setting);
        if input.options.csharp {
            for file in files.iter().filter(|path| self.matches(path)) {
                match input.graph.csharp_files.get(file) {
                    Some(None) => {}
                    Some(Some(path)) => anyhow::bail!(
                        "{RULE_ID}: {}: {}",
                        relative_slash_path(input.root, path),
                        input
                            .graph
                            .parse_error(path)
                            .unwrap_or("unreadable .NET input")
                    ),
                    None => {
                        if let Some(error) = input.graph.dotnet_solution_errors().first() {
                            anyhow::bail!(
                                "{RULE_ID}: {}: {}",
                                relative_slash_path(input.root, &error.path),
                                error.message
                            );
                        }
                        anyhow::bail!(
                            "{RULE_ID}: C# root `{}` is outside configured .NET projects",
                            relative_slash_path(input.root, file)
                        );
                    }
                }
            }
        } else if input.options.swift {
            // A package-wide glob includes Package.swift, which is not a target source.
            let mut sources = files.iter().filter(|path| self.matches(path)).peekable();
            if sources.peek().is_none() {
                anyhow::bail!("{RULE_ID}: Swift roots matched no Swift package sources");
            }
            for file in sources {
                validate_swift_root(input, file)?;
            }
        } else {
            let packages = input
                .config
                .tests
                .rust
                .packages
                .iter()
                .map(|package| {
                    normalize_path(&no_mistakes_core::config::resolve(
                        input.root,
                        Path::new(package),
                    ))
                })
                .collect::<Vec<_>>();
            for file in files.iter().filter(|path| self.matches(path)) {
                if !packages.iter().any(|package| file.starts_with(package)) {
                    anyhow::bail!(
                        "{RULE_ID}: Rust root `{}` is outside tests.rust.packages",
                        relative_slash_path(input.root, file)
                    );
                }
            }
        }
        for root in &input.options.roots {
            let Root::Function(selector) = root else {
                continue;
            };
            let function = &selector.function;
            let file = normalize_path(&no_mistakes_core::config::resolve(
                input.root,
                Path::new(&function.file),
            ));
            // Shared expansion omits excluded roots and returns both lists sorted.
            if files.binary_search(&file).is_ok()
                && nodes
                    .binary_search(&NodeId::symbol(&file, function.symbol.as_str()))
                    .is_err()
            {
                anyhow::bail!("{RULE_ID}: cannot resolve {language} function root `{}#{}`; check its declaration and {setting}",
                function.file, function.symbol);
            }
        }
        Ok(())
    }

    pub(super) fn validate_targets(&self, input: &ApplicationCheck<'_>) -> Result<()> {
        use super::super::config::Target;
        use no_mistakes_core::codebase::dependencies::graph::CallRoot;
        let (language, setting) = (self.name, self.setting);
        for target in &input.options.targets {
            let Target::Function(selector) = target else {
                continue;
            };
            let function = &selector.function;
            let file = normalize_path(&no_mistakes_core::config::resolve(
                input.root,
                Path::new(&function.file),
            ));
            if !self.matches(&file)
                || (input.options.swift && !input.graph.swift_package_files.contains(&file))
                || input
                    .graph
                    .expand_call_roots(&[CallRoot::Function {
                        file,
                        symbol: function.symbol.clone(),
                    }])
                    .is_empty()
            {
                anyhow::bail!("{RULE_ID}: cannot resolve {language} function target `{}#{}`; check its declaration and {setting}",
                function.file, function.symbol);
            }
        }
        Ok(())
    }
}

// A Swift file can be under a configured directory but excluded from every
// target. Its declarations may exist in the graph without any resolved calls.
fn validate_swift_root(input: &ApplicationCheck<'_>, file: &Path) -> Result<()> {
    if input.graph.swift_package_files.contains(file) {
        return Ok(());
    }
    if let Some((manifest, reason)) = input
        .graph
        .parse_errors()
        .filter(|(path, _)| {
            is_swift_manifest_file(path) && path.parent().is_some_and(|root| file.starts_with(root))
        })
        .max_by_key(|(path, _)| (path.components().count(), *path))
    {
        anyhow::bail!(
            "{RULE_ID}: {}: {reason}",
            relative_slash_path(input.root, manifest)
        );
    }
    anyhow::bail!(
        "{RULE_ID}: Swift root `{}` is outside configured Swift package targets",
        relative_slash_path(input.root, file)
    )
}
