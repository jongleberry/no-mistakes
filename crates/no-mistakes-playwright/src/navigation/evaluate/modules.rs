use super::state::MISSING;
use super::values::{TestCall, PLAYWRIGHT};
use super::{Evaluator, File, FileId, Memo, PathBuf, TextId, Value, Values, MODULE};

impl Evaluator<'_> {
    /// Load a file and run its top-level code, as importing it does.
    pub(super) fn load(&mut self, path: PathBuf) -> Option<FileId> {
        if let Some(id) = self.file_ids.get(&path) {
            return *id;
        }
        if self
            .abort_on_specs
            .is_some_and(|specs| specs.contains(&path))
        {
            self.hit_spec = true;
            return None;
        }
        let id = self.modules.facts(&path).map(|facts| {
            let id = self.files.len() as FileId;
            let text_count = facts.text_count();
            self.files.push(File {
                path: path.clone(),
                texts: vec![MISSING; text_count],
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
            let count = self.facts(id).side_effect_imports.len();
            for i in 0..count {
                let specifier = self.facts(id).side_effect_imports[i];
                let specifier = self.text_id(id, specifier);
                self.resolve(id, specifier);
                if self.hit_spec {
                    return None;
                }
            }
        }
        id
    }

    fn resolve(&mut self, importer: FileId, specifier: TextId) -> Option<FileId> {
        let name = self.texts[specifier as usize].clone();
        if matches!(&*name, "@playwright/test" | "playwright/test") {
            return Some(PLAYWRIGHT);
        }
        let importer = self.files[importer as usize].origin;
        if let Some(target) = self.files[importer as usize].imports.get(&specifier) {
            return *target;
        }
        let resolved = self
            .modules
            .resolve(&name, &self.files[importer as usize].path);
        let target = resolved.and_then(|path| self.load(path));
        if self.hit_spec {
            return None;
        }
        self.files[importer as usize]
            .imports
            .insert(specifier, target);
        target
    }

    pub(super) fn import(&mut self, file: FileId, specifier: TextId, name: TextId) -> Values {
        match self.resolve(file, specifier) {
            Some(module) => self.export(module, name),
            None => Values::one(Value::Unknown),
        }
    }

    pub(super) fn import_namespace(&mut self, file: FileId, specifier: TextId) -> Values {
        Values::one(
            self.resolve(file, specifier)
                .map_or(Value::Unknown, Value::Module),
        )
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
            let mut values = Values::default();
            let export_count = evaluator.facts(file).exports.len();
            for i in 0..export_count {
                let (export, value) = evaluator.facts(file).exports[i];
                if evaluator.text_id(file, export) == name {
                    values.extend(&evaluator.eval(file, value));
                }
            }
            if values.is_known() {
                return values;
            }
            if let Some(exports) = evaluator.commonjs(Value::Module(file)) {
                if evaluator.texts[name as usize].as_ref() == "default" {
                    return exports;
                }
                return evaluator.member(&exports, name);
            }
            let star_count = evaluator.facts(file).star_exports.len();
            if star_count > 0 {
                let origin = evaluator.files[file as usize].origin as usize;
                let star_index = match &evaluator.files[origin].star_index {
                    Some(cached) => cached.clone(),
                    None => {
                        let computed = evaluator.shared.and_then(|shared| {
                            let path = &evaluator.files[origin].path;
                            let facts = &evaluator.files[file as usize].facts;
                            shared.star_export_index(path, facts)
                        });
                        evaluator.files[origin].star_index = Some(computed.clone());
                        computed
                    }
                };
                let export_name = evaluator.texts[name as usize].clone();
                for position in 0..star_count {
                    if let Some(index) = &star_index {
                        if !index.should_visit(position, &export_name) {
                            continue;
                        }
                    }
                    let specifier = evaluator.facts(file).star_exports[position];
                    let specifier = evaluator.text_id(file, specifier);
                    values.extend(&evaluator.import(file, specifier, name));
                }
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
        let export_count = self.facts(file).exports.len();
        for i in 0..export_count {
            let value = self.facts(file).exports[i].1;
            values.extend(&self.eval(file, value));
        }
        let star_count = self.facts(file).star_exports.len();
        for i in 0..star_count {
            let specifier = self.facts(file).star_exports[i];
            let specifier = self.text_id(file, specifier);
            if let Some(module) = self.resolve(file, specifier) {
                let module = Values::one(Value::Module(module));
                values.extend(&self.members_of(&module));
            }
        }
        values
    }
}
