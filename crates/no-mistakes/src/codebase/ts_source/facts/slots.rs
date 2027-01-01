#[derive(Clone)]
enum TsFactSlot {
    Owned(Box<TsFileFacts>),
    Shared(Arc<TsFileFacts>),
}

impl TsFactSlot {
    fn as_facts(&self) -> &TsFileFacts {
        match self {
            Self::Owned(facts) => facts,
            Self::Shared(facts) => facts.as_ref(),
        }
    }

    fn into_owned(self) -> TsFileFacts {
        match self {
            Self::Owned(facts) => *facts,
            Self::Shared(facts) => Arc::unwrap_or_clone(facts),
        }
    }

    fn materialize_owned(&mut self) {
        if matches!(self, Self::Owned(_)) {
            return;
        }
        // Take the slot first so a uniquely owned Shared Arc can unwrap
        // instead of cloning after a temporary extra strong count.
        let taken = std::mem::replace(self, Self::Owned(Box::default()));
        *self = Self::Owned(Box::new(taken.into_owned()));
    }

    fn as_facts_mut(&mut self) -> &mut TsFileFacts {
        match self {
            Self::Owned(facts) => facts,
            Self::Shared(_) => unreachable!("shared slots were materialized"),
        }
    }
}

impl TsFileFacts {
    /// A unique named value re-export, either direct or via an imported binding.
    /// A computed initializer or a namespace is not proof of the exported value.
    pub(crate) fn runtime_reexport(&self, name: &str) -> Option<(&str, &str)> {
        let mut exports = self.exported_bindings.iter().filter(|b| b.exported == name);
        let binding = exports.next()?;
        if exports.next().is_some() {
            return None;
        }
        if let Some(source) = &binding.specifier {
            return Some((source, &binding.local));
        }
        let import = self.imported_bindings.iter().find(|b| {
            b.local == binding.local
                && !b.is_type_only
                && b.kind != crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
        })?;
        Some((&import.specifier, &import.imported))
    }

    pub fn defines_queue_sender_factory(&self) -> bool {
        self.queue_project
            .as_ref()
            .is_some_and(|facts| facts.defines_sender_factory())
    }

    pub fn has_jsdoc_imports(&self) -> bool {
        !self.jsdoc.imports.is_empty()
    }
}

impl std::fmt::Debug for TsFactMap {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}
impl TsFileFacts {
    pub fn cached_dynamic_import_reachers(&self) -> Option<&std::collections::HashSet<CallableId>> {
        let reachability = self.call_demand.import_reachability.as_ref()?;
        Some(&reachability.dynamic_import_reachers)
    }
}
