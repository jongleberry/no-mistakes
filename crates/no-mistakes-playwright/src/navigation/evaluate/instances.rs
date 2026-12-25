//! Tells the instances of a class apart, so each page object keeps its own path.
//!
//! The code of a class runs in a copy of its file for each instance. A copy has
//! its own parameters, `this` and results. What the module itself declares stays
//! in the original file.

use super::state::MISSING;
use super::{Evaluator, File, FileId, PathBuf, Receiver, Site};
use crate::navigation::ir::{ClassId, FileNavigation, FunctionId, VariableId};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use std::sync::Arc;

pub(super) type InstanceId = u32;

/// With more instances than this, the ones a class creates for itself are no
/// longer told apart by the instance that creates them.
const LIMIT: usize = 256;
/// Dense expression-result slots are kept only for small primary files.
const DENSE_RESULTS_LIMIT: usize = 256;

#[derive(Clone, Default)]
pub(super) struct Instances {
    /// The class of each instance and the `new` expression that creates it.
    /// Instances that only unknown code creates have no such expression.
    pub(super) all: Vec<(Site, Option<Site>)>,
    ids: FxHashMap<(Site, Option<Site>), InstanceId>,
    copies: FxHashMap<(FileId, InstanceId), FileId>,
}

impl File {
    /// A file without a path, imports or texts. Copies use those of `origin`.
    pub(super) fn new(origin: FileId, facts: Arc<FileNavigation>, primary: bool) -> Self {
        let results = if primary && facts.expressions.len() <= DENSE_RESULTS_LIMIT {
            vec![MISSING; facts.expressions.len()]
        } else {
            Vec::new()
        };
        Self {
            path: PathBuf::new(),
            facts,
            origin,
            owner: None,
            imports: fx_map(),
            texts: Vec::new(),
            results,
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn instance(&mut self, class: Site, creator: Option<Site>) -> InstanceId {
        let creator = creator.map(|creator| self.creator(creator));
        if let Some(id) = self.instances.ids.get(&(class, creator)) {
            return *id;
        }
        let shared = creator.map(|creator| self.original(creator));
        if self.instances.all.len() >= LIMIT && shared != creator {
            return self.instance(class, shared);
        }
        let id = self.instances.all.len() as InstanceId;
        self.instances.all.push((class, creator));
        self.instances.ids.insert((class, creator), id);
        id
    }

    pub(super) fn class_of(&self, instance: InstanceId) -> Site {
        self.instances.all[instance as usize].0
    }

    /// The `new` expression, as the instance that runs it sees it. An object that
    /// creates its own kind again would never end, so that one is shared.
    fn creator(&self, creator: Site) -> Site {
        let original = self.original(creator);
        let mut file = creator.0;
        while let Some(owner) = self.files[file as usize].owner {
            let Some(outer) = self.instances.all[owner as usize].1 else {
                break;
            };
            if self.original(outer) == original {
                return original;
            }
            file = outer.0;
        }
        creator
    }

    fn original(&self, (file, id): Site) -> Site {
        (self.files[file as usize].origin, id)
    }

    /// The class itself, when the code that names it runs in a copy.
    pub(super) fn declared_class(&self, class: Site) -> Site {
        if self.is_nested(class) {
            class
        } else {
            self.original(class)
        }
    }

    fn is_nested(&self, (file, class): (FileId, ClassId)) -> bool {
        self.facts(file).classes[class as usize].nested
    }

    /// A function of `class` as this receiver runs it. A class inside a function
    /// can use the variables of that function, so its instances share the code.
    pub(super) fn own_function(
        &mut self,
        class: Site,
        function: FunctionId,
        receiver: Receiver,
    ) -> Site {
        match receiver {
            Receiver::Instance(instance)
                if !self.is_nested(class) && !self.is_nested(self.class_of(instance)) =>
            {
                (self.copy(class.0, instance), function)
            }
            _ => (class.0, function),
        }
    }

    fn copy(&mut self, file: FileId, instance: InstanceId) -> FileId {
        if let Some(copy) = self.instances.copies.get(&(file, instance)) {
            return *copy;
        }
        let copy = self.files.len() as FileId;
        self.files.push(File {
            owner: Some(instance),
            ..File::new(file, self.facts_arc(file), false)
        });
        self.instances.copies.insert((file, instance), copy);
        copy
    }

    /// The file that holds a variable: the original one for the module's own.
    pub(super) fn variable_file(&self, file: FileId, variable: VariableId) -> FileId {
        let current = &self.files[file as usize];
        let origin = current.origin;
        if origin != file
            && current
                .facts
                .module_variables
                .binary_search(&variable)
                .is_ok()
        {
            origin
        } else {
            file
        }
    }
}
