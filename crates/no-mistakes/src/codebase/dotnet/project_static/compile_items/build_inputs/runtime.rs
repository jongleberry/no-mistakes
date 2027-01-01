use super::super::attribute;
use super::{BuildInputs, Node};
use crate::codebase::dotnet::{DotnetFactMap, DotnetProjectFacts};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub(super) struct References {
    unknown: bool,
    names: BTreeSet<String>,
    outputs: BTreeSet<String>,
}

impl BuildInputs {
    // This item pass visits imports and target bodies even when an SDK
    // evaluation supplied the active compile list.
    pub(in crate::codebase::dotnet) fn observe_runtime(&mut self, item: Node<'_, '_>) {
        let tag = item.tag_name().name();
        let refs = &mut self.runtime;
        if tag.eq_ignore_ascii_case("Exec") || tag.eq_ignore_ascii_case("MSBuild") {
            // Tasks may invoke arbitrary commands or build a transitive input.
            refs.unknown = true;
        } else if tag.eq_ignore_ascii_case("Reference")
            || tag.eq_ignore_ascii_case("PackageReference")
            || tag.eq_ignore_ascii_case("GlobalPackageReference")
        {
            if let Some(value) = attribute(item, "Include").or_else(|| attribute(item, "Update")) {
                refs.reference(value);
            }
            if let Some(hint) = attribute(item, "HintPath") {
                refs.reference(hint);
            }
        } else if tag.eq_ignore_ascii_case("HintPath") {
            refs.reference(item.text().unwrap_or_default());
        } else if tag.eq_ignore_ascii_case("PackageId") || tag.eq_ignore_ascii_case("AssemblyName")
        {
            refs.outputs
                .insert(item.text().unwrap_or_default().trim().to_ascii_lowercase());
        }
    }
}

impl References {
    fn reference(&mut self, value: &str) {
        for entry in value.split(';') {
            let name = entry.split(',').next().unwrap_or_default().trim();
            if uncertain(name) {
                self.unknown = true;
                return;
            }
            let path = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(name));
            let leaf = path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            self.names
                .insert(leaf.strip_suffix(".dll").unwrap_or(&leaf).to_owned());
        }
    }

    fn matches(&self, project: &DotnetProjectFacts) -> bool {
        let outputs = &project.build_patterns.runtime.outputs;
        uncertain(&project.assembly_name)
            || self
                .names
                .contains(&project.assembly_name.to_ascii_lowercase())
            || outputs
                .iter()
                .any(|name| uncertain(name) || self.names.contains(name))
    }
}

fn uncertain(name: &str) -> bool {
    name.is_empty() || name.contains(['$', '@', '%', '*', '?'])
}

impl DotnetFactMap {
    /// A negative compilation check cannot exclude runtime or build-time
    /// users. Treat references to local outputs conservatively since a local
    /// binary can itself depend on the edited compilation.
    #[doc(hidden)]
    pub fn may_observe_source(&self, project: &DotnetProjectFacts, changed: &Path) -> bool {
        let refs = &project.build_patterns.runtime;
        refs.unknown
            || !project.unresolved_package_references.is_empty()
            || (!refs.names.is_empty() && self.projects.values().any(|other| refs.matches(other)))
            || project.compile_files.iter().any(|path| {
                self.files.get(path).is_none_or(|file| {
                    file.has_parse_error
                        || changed
                            .file_name()
                            .and_then(|s| s.to_str())
                            .is_none_or(|name| file.runtime_inputs.may_read(name))
                })
            })
    }
}
