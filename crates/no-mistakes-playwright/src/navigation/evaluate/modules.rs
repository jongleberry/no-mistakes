use super::playwright::Handle;
use super::state::MISSING;
use super::values::{TestCall, PLAYWRIGHT};
use super::{Evaluator, File, FileId, Memo, PathBuf, TextId, Value, Values};
use crate::navigation::ir::MODULE;

impl Evaluator<'_> {
    /// Load a file and run its top-level code, as importing it does.
    pub(super) fn load(&mut self, path: PathBuf) -> Option<FileId> {
        if let Some(id) = self.file_ids.get(&path) {
            return *id;
        }
        let id = self.modules.facts(&path).map(|facts| {
            let id = self.files.len() as FileId;
            let text_count = facts.text_count();
            self.files.push(File {
                path: path.clone(),
                texts: if text_count <= super::state::DENSE_LIMIT {
                    vec![MISSING; text_count]
                } else {
                    Vec::new()
                },
                ..File::new(id, facts, true)
            });
            id
        });
        if id.is_none() && self.modules.is_unparsed(&path) {
            self.unparsed.insert(path.clone());
        }
        self.file_ids.insert(path, id);
        if let Some(id) = id {
            self.reach(id, MODULE);
            let facts = self.facts_arc(id);
            for specifier in &facts.side_effect_imports {
                let specifier = self.text_id(id, *specifier);
                self.resolve(id, specifier);
            }
        }
        id
    }

    fn resolve(&mut self, importer: FileId, specifier: TextId) -> Option<FileId> {
        let name = self.texts[specifier as usize].as_str();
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
                "expect" => Value::Playwright(Handle::Expect),
                name => Handle::property(Value::Playwright(Handle::Namespace), name),
            });
        }
        self.memoized(Memo::Export(file, name), |evaluator| {
            let facts = evaluator.facts_arc(file);
            let mut values = Values::default();
            let (start, end) = {
                let target = evaluator.texts[name as usize].as_str();
                let start = facts
                    .exports
                    .partition_point(|&(export, _)| facts.text(export) < target);
                let end = start
                    + facts.exports[start..]
                        .partition_point(|&(export, _)| facts.text(export) == target);
                (start, end)
            };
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
        let facts = self.facts_arc(file);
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
