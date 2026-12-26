// Nested helpers can call siblings and themselves. Resolve each call in its
// lexical scope before adding the remaining module calls to the summary.
fn summarize_calls(root: &StmtFunctionDef, postponed: bool) -> CallEffects {
    let mut summary = CallEffects::default();
    let mut pending = vec![(root.body.as_slice(), None, false)];
    let mut seen = BTreeSet::new();
    let mut scopes = Vec::new();
    while let Some((statements, parent, class)) = pending.pop() {
        if !seen.insert(statements.first().map(Ranged::start)) {
            continue;
        }
        let mut body = BodyEffects {
            postponed,
            class,
            ..BodyEffects::default()
        };
        body.visit_body(statements);
        summary
            .writes
            .extend(body.globals.intersection(&body.writes).cloned());
        let current = scopes.len();
        scopes.push((body.nested, body.globals, parent));
        pending.extend(
            body.classes
                .into_iter()
                .map(|class| (class, Some(current), true)),
        );
        for call in body.calls {
            let mut scope = Some(current);
            while let Some(index) = scope {
                let (helpers, globals, outer) = &scopes[index];
                if globals.contains(&call) {
                    // A global declaration bypasses enclosing local helpers.
                    scope = None;
                    break;
                }
                if let Some(targets) = helpers.get(&call) {
                    pending.extend(
                        targets
                            .iter()
                            .filter(|f| runs_body(f))
                            .map(|target| (target.body.as_slice(), Some(index), false)),
                    );
                    break;
                }
                scope = *outer;
            }
            if scope.is_none() {
                summary.calls.insert(call);
            }
        }
    }
    summary
}

impl Reader<'_> {
    // Follow the same module functions as direct_call, without spending
    // more call budget or growing the native stack on recursive helpers.
    fn invalidate_globals(&mut self, mut pending: Vec<usize>) -> bool {
        let mut seen = BTreeSet::new();
        let mut changed = false;
        while let Some(position) = pending.pop() {
            if !self.has_globals || !seen.insert(position) {
                continue;
            }
            let function = self.definitions[&position];
            if !runs_body(function) {
                continue;
            }
            let effects = self
                .effects
                .entry(position)
                .or_insert_with(|| summarize_calls(function, self.postponed));
            for call in &effects.calls {
                pending.extend(self.file.functions.get(call));
                pending.extend(self.possible.get(call).into_iter().flatten());
            }
            let scope = self.scopes.last_mut().expect("call scope");
            for name in &effects.writes {
                scope.global_writes.insert(name.clone(), None);
                scope.global_imports.remove(name);
                scope.uncertain_globals.insert(name.clone());
                changed = true;
            }
        }
        changed
    }
}
