use super::state::MISSING;
use super::values::{TestCall, PLAYWRIGHT};
use super::{Evaluator, File, FileId, Memo, PathBuf, TextId, Value, Values, MODULE};

impl Evaluator<'_> {
    /// Load a file and run its top-level code, as importing it does.
    pub(super) fn load(&mut self, path: PathBuf) -> Option<FileId> {
        if let Some(id) = self.file_ids.get(&path) {
            return *id;
        }
        let id = self.modules.facts(&path).map(|facts| {
            let id = self.files.len() as FileId;
            self.files.push(File {
                path: path.clone(),
                texts: if facts.text_count() <= super::state::DENSE_LIMIT {
                    vec![MISSING; facts.text_count()]
                } else {
                    Vec::new()
                },
                ..File::new(id, facts)
            });
            id
        });
        if id.is_none() && self.modules.is_unparsed(&path) {
            self.unparsed.insert(path.clone());
        }
        self.file_ids.insert(path, id);
        if let Some(id) = id {
            self.reach(id, MODULE);
            for specifier in &self.facts(id).side_effect_imports {
                let specifier = self.text_id(id, *specifier);
                self.resolve(id, specifier);
            }
        }
        id
    }

    fn resolve(&mut self, importer: FileId, specifier: TextId) -> Option<FileId> {
        let name = &*self.texts[specifier as usize];
        if matches!(name, "@playwright/test" | "playwright/test") {
            return Some(PLAYWRIGHT);
        }
        let importer = self.files[importer as usize].origin;
        let file = &self.files[importer as usize];
        if let Some(target) = file.imports.get(&specifier) {
            return *target;
        }
        let target = self
            .modules
            .resolve(name, &file.path)
            .and_then(|path| self.load(path));
        self.files[importer as usize]
            .imports
            .insert(specifier, target);
        target
    }

    pub(super) fn import(&mut self, file: FileId, specifier: TextId, name: TextId) -> Values {
        match self.resolve(file, specifier) {
            Some(module) => self.export(module, name),
            None => {
                // An opaque extension can be used before its registration
                // callback is ever visited (for example through a merge).
                self.has_base_override |= self.texts[name as usize] == "test";
                Values::one(Value::Unknown)
            }
        }
    }

    pub(super) fn import_namespace(&mut self, file: FileId, specifier: TextId) -> Values {
        Values::one(
            self.resolve(file, specifier)
                .map_or(Value::Unknown, Value::Module),
        )
    }

    /// A package can export an extended test under any name. Check the
    /// registration site instead of guessing from an import's exported name.
    pub(super) fn opaque_test(
        &self,
        file: FileId,
        callee: crate::navigation::ir::Expr,
        arguments: &super::Arguments,
    ) -> bool {
        use crate::navigation::ir::{entries, Expr};
        if arguments.given.len() < 2
            || !arguments
                .from(1)
                .iter()
                .any(|value| matches!(value, Value::Function(..)))
        {
            return false;
        }
        let binding = match callee {
            Expr::Member(object, name) if self.facts(file).text(name) == "test" => {
                self.expression(file, object)
            }
            other => other,
        };
        let Expr::Variable(variable) = binding else {
            return false;
        };
        let origin = self.variable_file(file, variable);
        entries(&self.facts(origin).definitions, variable).any(|id| {
            matches!(
                self.expression(origin, id),
                Expr::Import(..) | Expr::Namespace(_)
            )
        })
    }

    /// What `require` or a dynamic `import` returns.
    pub(super) fn require(&mut self, file: FileId, specifiers: &Values) -> Values {
        let mut values = Values::default();
        for specifier in specifiers.iter() {
            let Value::Text(specifier) = specifier else {
                values.insert(Value::Unknown);
                continue;
            };
            let module = self.import_namespace(file, specifier);
            for module in module.iter() {
                match self.commonjs(module) {
                    Some(exports) => values.extend(&exports),
                    None => values.insert(module),
                };
            }
        }
        values
    }

    fn commonjs(&mut self, module: Value) -> Option<Values> {
        let Value::Module(file) = module else {
            return None;
        };
        let exports = self.files.get(file as usize)?.facts.commonjs?;
        Some(self.eval(file, exports))
    }

    pub(super) fn export(&mut self, file: FileId, name: TextId) -> Values {
        if file == PLAYWRIGHT {
            return Values::one(match &*self.texts[name as usize] {
                "test" | "default" => Value::Test(TestCall::Run, None),
                "mergeTests" => Value::MergeTests,
                "Page" | "Frame" => Value::PageType,
                _ => Value::Unknown,
            });
        }
        self.memoized(Memo::Export(file, name), |evaluator| {
            let facts = evaluator.facts(file);
            let mut values = Values::default();
            let target = &*evaluator.texts[name as usize];
            let start = facts
                .exports
                .partition_point(|&(export, _)| facts.text(export) < target);
            let end = start
                + facts.exports[start..]
                    .partition_point(|&(export, _)| facts.text(export) == target);
            for &(_, value) in &facts.exports[start..end] {
                values.extend(&evaluator.eval(file, value));
            }
            if values.is_known() {
                return values;
            }
            if let Some(exports) = evaluator.commonjs(Value::Module(file)) {
                if evaluator.texts[name as usize] == "default" {
                    return exports;
                }
                return evaluator.member(&exports, name);
            }
            for specifier in &facts.star_exports {
                let specifier = evaluator.text_id(file, *specifier);
                values.extend(&evaluator.import(file, specifier, name));
            }
            values
        })
    }

    /// The named, default and star exports of a module. `module.exports = value`
    /// is not among them: [`Self::require`] reads that one.
    pub(super) fn exports(&mut self, file: FileId) -> Values {
        let mut values = Values::default();
        if file == PLAYWRIGHT {
            return values;
        }
        let facts = self.facts(file);
        for (_, value) in &facts.exports {
            values.extend(&self.eval(file, *value));
        }
        for specifier in &facts.star_exports {
            let specifier = self.text_id(file, *specifier);
            if let Some(module) = self.resolve(file, specifier) {
                let module = Values::one(Value::Module(module));
                values.extend(&self.members_of(&module));
            }
        }
        values
    }
}
