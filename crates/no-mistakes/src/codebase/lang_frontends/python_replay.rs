#[derive(Default)]
struct Exits<'a> {
    calls: Vec<&'a ruff_python_ast::ExprCall>,
    call_depth: usize,
    scope: usize,
    // Only reads before the first write can see a previous iteration.
    written: std::collections::BTreeSet<(usize, String)>,
    reads: Vec<TrackedRead>,
    breaks: Vec<Branch>,
    continues: Vec<Branch>,
}

struct TrackedRead {
    local: String,
    suffix: String,
    name: String,
    offset: usize,
    owner: usize,
    callees: Vec<String>,
}

impl Exits<'_> {
    fn repeat_calls(&self, reader: &mut Reader<'_>, state: &Branch) {
        if self.calls.is_empty() {
            return;
        }
        let saved = Branch::save(reader);
        state.clone().restore(reader);
        for call in &self.calls {
            reader.string_target(call);
        }
        saved.restore(reader);
    }

    fn at(reader: &Reader<'_>) -> Self {
        Self {
            call_depth: reader.call_names.len(),
            scope: reader.scopes.len() - 1,
            ..Self::default()
        }
    }

    fn repeat_reads(
        &self,
        file: &mut Names,
        modules: &BTreeMap<String, Option<String>>,
        globals: &BTreeMap<String, Option<String>>,
        uncertain: &std::collections::BTreeSet<String>,
    ) {
        for read in &self.reads {
            if read
                .callees
                .iter()
                .any(|callee| globals.contains_key(callee) && !uncertain.contains(callee))
            {
                continue;
            }
            let bindings = if read.owner == 0 && self.scope != 0 {
                globals
            } else {
                modules
            };
            if let Some(module) = provider(bindings.get(&read.local).and_then(Option::as_ref)) {
                file.record(
                    (module.clone() + &read.suffix, read.name.clone()),
                    read.offset,
                );
            }
        }
    }
}

impl<'a> Reader<'a> {
    fn track_loop_call(&mut self, call: &'a ruff_python_ast::ExprCall) {
        if self.exits.is_empty() {
            return;
        }
        let mut base = call.func.as_ref();
        while let Expr::Attribute(attr) = base {
            base = &attr.value;
        }
        let Expr::Name(name) = base else { return };
        let owner = self.lookup_binding(name.id.as_str()).1;
        let key = (owner, name.id.to_string());
        for exits in &mut self.exits {
            if exits.scope + 1 == self.scopes.len() && !exits.written.contains(&key) {
                exits.calls.push(call);
            }
        }
    }
}
