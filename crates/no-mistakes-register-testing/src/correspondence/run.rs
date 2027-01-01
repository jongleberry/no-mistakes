use super::{
    fx_map, messages, Application, Check, ClassifiedFinding, Direction, FindingKind, FxHashMap,
    Language, Path, PathBuf, TestLocation,
};
use rayon::prelude::*;

impl Application<'_> {
    pub(super) fn package<'p>(&'p self, file: &'p Path) -> Option<&'p Path> {
        match self.layout.options.language {
            Language::Rust => self.graph.rust_test_facts.owner(file),
            Language::TypeScript => file
                .ancestors()
                .find(|ancestor| self.package_roots.contains(*ancestor))
                .or_else(|| file.ancestors().find(|ancestor| *ancestor == self.root)),
            Language::Go => file
                .ancestors()
                .find(|ancestor| {
                    self.language_roots.contains(*ancestor)
                        || self.visible.contains(ancestor.join("go.mod").as_path())
                })
                .filter(|ancestor| self.language_roots.contains(*ancestor)),
            _ => file
                .ancestors()
                .find(|ancestor| self.language_roots.contains(*ancestor)),
        }
    }

    pub(super) fn run(&self) -> Vec<ClassifiedFinding> {
        let tests: FxHashMap<&Path, TestLocation> = self
            .inventory
            .iter()
            .filter_map(|&file| Some((file, self.test_location(file, self.package(file)?)?)))
            .collect();
        let subjects: Vec<_> = self
            .inventory
            .iter()
            .copied()
            .collect::<Vec<_>>()
            .par_iter()
            .map(|&file| self.check_file(file, &tests))
            .collect();
        let mut covered = fx_map::<PathBuf, ()>();
        let mut findings = Vec::new();
        for (coverage, file_findings) in subjects {
            covered.extend(coverage.into_iter().map(|source| (source, ())));
            findings.extend(file_findings);
        }
        if self.layout.options.checks(Check::Location)
            && self.layout.options.direction != Direction::TestToSource
        {
            for &file in &self.inventory {
                if !tests.contains_key(file)
                    && !covered.contains_key(file)
                    && self.package(file).is_some()
                    && !self.graph.rust_test_facts.failed.contains(file)
                {
                    findings.push(self.finding(
                        file,
                        1,
                        FindingKind::SourceLocation,
                        &self.missing_test(file),
                        None,
                    ));
                }
            }
        }
        if self.layout.options.language == Language::Rust {
            for manifest in &self.graph.rust_test_facts.failed_manifests {
                if manifest
                    .parent()
                    .is_some_and(|dir| self.inventory.iter().any(|file| file.starts_with(dir)))
                {
                    findings.push(self.unanalyzable(
                        manifest,
                        FindingKind::ManifestParseFailure,
                        messages::MANIFEST_PARSE_FAILURE,
                    ));
                }
            }
        }
        findings
    }
}
