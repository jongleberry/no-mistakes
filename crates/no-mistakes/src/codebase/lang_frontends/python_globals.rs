// A write shadows both the module alias and any from-import metadata.
// Ordinary values and missing names are equivalent for provider discovery.
#[derive(PartialEq, Eq)]
struct Global<'a> {
    module: Option<&'a String>,
    import: Option<&'a (String, String)>,
    function: Option<usize>,
}

impl<'a> Global<'a> {
    fn written(value: &'a Option<String>, import: Option<&'a (String, String)>) -> Self {
        Self {
            module: value.as_ref(),
            import,
            function: None,
        }
    }

    fn ambiguous_provider(&self, other: &Self) -> bool {
        self != other && (provider(self.module).is_some() || provider(other.module).is_some())
    }
}

impl Reader<'_> {
    // During a join the live innermost scope is just one of the paths.
    fn visible_global(&self, name: &str, depth: usize) -> Global<'_> {
        for scope in self.scopes[..depth].iter().rev() {
            if let Some(value) = scope.global_writes.get(name) {
                return Global::written(value, scope.global_imports.get(name));
            }
        }
        Global {
            module: self.scopes[0].modules.get(name).and_then(Option::as_ref),
            import: self.file.bindings.get(name),
            function: self.file.functions.get(name).copied(),
        }
    }
}

impl Branch {
    fn global<'a>(&'a self, name: &str, reader: &'a Reader<'_>) -> Global<'a> {
        match self.global_writes.get(name) {
            Some(value) => Global::written(value, self.global_imports.get(name)),
            None => reader.visible_global(name, reader.scopes.len() - 1),
        }
    }
}

impl Reader<'_> {
    fn executing(&self) -> bool {
        self.scopes.len() == 1
            || self
                .scopes
                .last()
                .is_some_and(|scope| scope.executing || scope.deferred_body)
    }

    fn in_deferred_body(&self) -> bool {
        self.scopes.iter().any(|scope| scope.deferred_body)
    }

    fn writes_exports(&self) -> bool {
        self.scopes.len() == 1
            || self.scopes.last().is_some_and(|scope| {
                scope.executing && scope.globals.contains("__all__") && !self.in_deferred_body()
            })
    }
}
