use super::{LangFactMap, LangFileFacts, Scope};
use std::collections::BTreeSet;
use std::path::PathBuf;

// Resolve dependencies from the requesting test's perspective, including
// overrides of dependencies used by an inherited fixture.
pub(crate) fn providers(test: &LangFileFacts, facts: &LangFactMap) -> BTreeSet<PathBuf> {
    let mut targets = BTreeSet::new();
    let Some(local) = facts.pytest.get(&test.path) else {
        return targets;
    };
    let mut scopes = vec![(&test.path, &local.module)];
    for dir in test.path.ancestors().skip(1) {
        let path = dir.join("conftest.py");
        if let Some((file, provider)) = facts
            .files
            .get(&path)
            .filter(|file| file.package == test.package)
            .zip(facts.pytest.get(&path))
        {
            scopes.push((&file.path, &provider.module));
        }
    }
    resolve(&scopes, &mut targets);
    for class in &local.classes {
        scopes.insert(0, (&test.path, class));
        resolve(&scopes, &mut targets);
        scopes.remove(0);
    }
    targets
}

fn resolve(scopes: &[(&PathBuf, &Scope)], targets: &mut BTreeSet<PathBuf>) {
    let mut pending: Vec<_> = scopes[0].1.requests.iter().map(|name| (name, 0)).collect();
    let mut seen = BTreeSet::new();
    while let Some((name, start)) = pending.pop() {
        if !seen.insert((name, start)) {
            continue;
        }
        for (index, &(path, scope)) in scopes.iter().enumerate().skip(start) {
            let Some(args) = scope.definitions.get(name) else {
                continue;
            };
            targets.insert(path.clone());
            // A fixture requesting its own name extends the next outer definition.
            pending.extend(
                args.iter()
                    .map(|arg| (arg, if arg == name { index + 1 } else { 0 })),
            );
            break;
        }
    }
}
