use super::flow::Seen;
use super::{fx_map, AssignmentIndex, Bindings, Facts, Path, ValueExpression};

impl Bindings<'_> {
    /// Whether `name`, or its member at `path`, can hold an unbounded value that
    /// a statement wrote before `at`, or another function anywhere, because that
    /// one can run before `at`. `None` when nothing writes the name again.
    pub(super) fn assignment_unbounded(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        path: &[&str],
        seen: &mut Seen,
    ) -> Option<bool> {
        if !self.numeric_parameter_bounds_only {
            return None;
        }
        let assignments = self.assignments.get_or_init(|| prepare(self.facts));
        let writes = assignments
            .get(&(file, scope, name))
            .map_or(&[][..], Vec::as_slice);
        let overwritten = self
            .overwritten(file, scope, name)
            .filter(|local| local.declared_at <= at);
        if writes.is_empty() && overwritten.is_none() {
            return None;
        }
        let end = writes.partition_point(|write| write.completed_at <= at);
        let values = self.values.get(&(file, scope, name));
        let mut binding = values.and_then(|values| {
            let index = values.partition_point(|binding| binding.declared_at <= at);
            index
                .checked_sub(1)
                .and_then(|index| values.get(index))
                .copied()
        });
        binding = binding
            .into_iter()
            .chain(overwritten)
            .max_by_key(|binding| binding.declared_at);
        let initial = writes
            .iter()
            .filter_map(|write| write.initial.as_deref())
            .filter(|initial| initial.declared_at <= at)
            .max_by_key(|initial| initial.declared_at);
        let declared_at = binding
            .map_or(0, |binding| binding.declared_at)
            .max(initial.map_or(0, |initial| initial.declared_at));
        let initial = initial.filter(|initial| initial.declared_at == declared_at);
        binding = binding.filter(|binding| binding.declared_at == declared_at);
        let owner = initial
            .map(|initial| initial.owner)
            .or_else(|| binding.map(|binding| binding.owner));
        for write in &writes[end..] {
            let elsewhere = owner.is_some_and(|owner| owner != write.owner);
            let key = (scope, name.to_string(), write.completed_at);
            if elsewhere
                && self.written_unbounded(file, key, &write.value, path, seen) == Some(true)
            {
                return Some(true);
            }
        }
        let mut found = false;
        for write in writes[..end]
            .iter()
            .rev()
            .take_while(|write| write.completed_at >= declared_at)
        {
            found = true;
            let key = (scope, name.to_string(), write.completed_at);
            match self.written_unbounded(file, key, &write.value, path, seen) {
                Some(false) => {}
                Some(true) => return Some(true),
                None => return Some(false),
            }
            if write.unconditional && owner == Some(write.owner) {
                return Some(false);
            }
        }
        if !found && initial.is_none() && overwritten.is_none() {
            return None;
        }
        let value = initial
            .map(|initial| &initial.value)
            .or_else(|| binding.map(|binding| &binding.value));
        let Some(value) = value else {
            return Some(self.parameter_at(file, scope, name, at));
        };
        let key = (scope, name.to_string(), declared_at);
        self.written_unbounded(file, key, value, path, seen)
            .or(Some(false))
    }

    /// One value written to a name. `None` when that write is being judged already.
    fn written_unbounded(
        &self,
        file: &Path,
        key: (usize, String, u32),
        value: &ValueExpression,
        path: &[&str],
        seen: &mut Seen,
    ) -> Option<bool> {
        if !seen.bindings.insert(key.clone()) {
            return None;
        }
        let members = path.iter().map(ToString::to_string).collect();
        let judged = (file.to_path_buf(), key.0, key.1.clone(), key.2, members);
        let unbounded =
            !seen.judged.contains(&judged) && self.read_unbounded(file, value, path, seen);
        seen.bindings.remove(&key);
        // A write that a cycle cut short is kept too: the write that it met is still
        // being judged, together with everything else that this one can hold.
        if !unbounded {
            seen.judged.insert(judged);
        }
        Some(unbounded)
    }
}

fn prepare(facts: &dyn Facts) -> AssignmentIndex<'_> {
    let mut assignments: AssignmentIndex<'_> = fx_map();
    for file in facts.graph_file_universe() {
        let Some(ts) = facts.get_ts_facts(file) else {
            continue;
        };
        for write in &ts.value_flow.identifier_writes {
            if let Some(assigned) = write.assigned.as_deref() {
                assignments
                    .entry((file, write.scope, &write.name))
                    .or_default()
                    .push(assigned);
            }
        }
    }
    for writes in assignments.values_mut() {
        writes.sort_by_key(|write| write.completed_at);
    }
    assignments
}
