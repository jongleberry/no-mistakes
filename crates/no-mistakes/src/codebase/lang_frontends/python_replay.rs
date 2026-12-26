#[derive(Default)]
struct Exits {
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

impl Exits {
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
            if let Some(Some(module)) = bindings.get(&read.local) {
                file.record(
                    (module.clone() + &read.suffix, read.name.clone()),
                    read.offset,
                );
            }
        }
    }
}
