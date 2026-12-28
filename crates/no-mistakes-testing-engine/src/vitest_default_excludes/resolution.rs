use super::{Candidate, ExcludeArray, Export, Key, SpreadImport, Write};
use crate::vitest_default_excludes::Imports;

impl Candidate {
    // File mode visits local literals separately. Only imported writes after
    // the last local replacement can contribute a new project here.
    pub(in crate::vitest_default_excludes) fn imported_tail(&self) -> Option<Self> {
        let tail = self
            .0
            .rsplit(|write| !matches!(write, Write::Import { .. } | Write::Unknown))
            .next()?;
        tail.iter()
            .any(|write| {
                matches!(
                    write,
                    Write::Import {
                        key: Key::Test | Key::RootProjects | Key::Projects,
                        ..
                    }
                )
            })
            .then(|| Self(tail.to_vec()))
    }

    pub fn imports(&self) -> impl Iterator<Item = &SpreadImport> {
        let mut imports = Vec::new();
        self.collect_imports(&mut imports);
        imports.into_iter()
    }

    fn collect_imports<'a>(&'a self, imports: &mut Vec<&'a SpreadImport>) {
        for write in &self.0 {
            match write {
                Write::Import { import, .. } => imports.push(import),
                Write::Set(array) => imports.extend(&array.imports),
                Write::Projects(projects) => {
                    for project in projects {
                        project.collect_imports(imports);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn resolve(&self, imports: Option<&Imports>) -> Vec<ExcludeArray> {
        let mut values = Vec::new();
        for write in &self.0 {
            if let Write::Import { import, line, key } = write {
                if let Some(Export::Object {
                    test,
                    exclude,
                    root_projects,
                    projects,
                }) = imports.and_then(|map| map.get(import))
                {
                    let object = match key {
                        Key::Test => test,
                        Key::Exclude => exclude,
                        Key::RootProjects => root_projects,
                        Key::Projects => projects,
                    };
                    for item in &object.0 {
                        item.apply(&mut values, None, Some(*line));
                    }
                    continue;
                }
            }
            write.apply(&mut values, imports, None);
        }
        values
    }
}

impl Write {
    fn apply(
        &self,
        values: &mut Vec<ExcludeArray>,
        imports: Option<&Imports>,
        imported_line: Option<usize>,
    ) {
        match self {
            Self::Clear => values.clear(),
            Self::Set(array) => values.push(array.clone()),
            Self::Projects(projects) => {
                values.extend(projects.iter().flat_map(|project| project.resolve(imports)));
            }
            Self::Unknown | Self::Import { .. } => {
                for array in values {
                    array.uncertain_override = true;
                }
                return;
            }
        }
        if let Some(line) = imported_line {
            // The helper owns its imports and var bindings. Lint coverage in
            // the importing config cannot prove anything about those bindings.
            for array in values {
                array.line = line;
                array.unknown |= array.var_spread || !array.imports.is_empty();
                array.imports.clear();
            }
        }
    }
}
