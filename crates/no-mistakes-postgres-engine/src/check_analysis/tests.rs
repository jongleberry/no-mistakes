use super::{
    locate::{Located, Locator},
    BindingSource, Bindings,
};
use no_mistakes_ts_facts::{
    ast::with_program,
    extract::{extract_import_facts_from_program_with_source, ImportFacts},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

impl BindingSource for BTreeMap<PathBuf, ImportFacts> {
    fn bindings(&self, path: &Path) -> Option<Bindings<'_>> {
        let facts = self.get(path)?;
        Some(Bindings {
            exported_bindings: &facts.exported_bindings,
            imported_bindings: &facts.imported_bindings,
            star_reexport_specifiers: &facts.star_reexport_specifiers,
        })
    }
    fn source_failed(&self, _: &Path) -> bool {
        false
    }
    fn note_resolution(&self) {}
}

#[test]
fn the_locator_distinguishes_absent_from_unprovable() {
    let src = crate::test_support::rule_fixture_root("postgres-required-predicates")
        .with_file_name("variants")
        .join("imported-barrel-ambiguous/src");
    let mut files = BTreeMap::new();
    for name in ["index.mts", "one.mts", "two.mts"] {
        let path = src.join(name);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = with_program(&path, &source, |program, source| {
            extract_import_facts_from_program_with_source(program, source)
        })
        .unwrap();
        files.insert(path, facts);
    }
    let mut locator = Locator::new(&files, |specifier: &str, from: &Path| {
        let target = from.parent()?.join(specifier);
        files.contains_key(&target).then_some(target)
    });
    let index = src.join("index.mts");
    // Two different declarations behind `export *` make the name ambiguous.
    assert_eq!(locator.locate(&index, "visibleSql"), Located::Unknown);
    assert_eq!(locator.locate(&index, "neverDeclared"), Located::Absent);
    // `export *` never forwards a default export.
    assert_eq!(locator.locate(&index, "default"), Located::Absent);
    assert_eq!(
        locator.locate(&src.join("one.mts"), "visibleSql"),
        Located::Found(src.join("one.mts"), "visibleSql".to_string())
    );
    // A module outside the scanned files cannot be proven either way.
    assert_eq!(
        locator.locate(Path::new("/nowhere/outside.mts"), "visibleSql"),
        Located::Unknown
    );
    assert_eq!(
        locator.target("./one.mts", &index),
        Some(src.join("one.mts"))
    );
    assert_eq!(locator.target("./missing.mts", &index), None);
}
