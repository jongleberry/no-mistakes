use super::super::super::filters::ProjectTestFilter;
use super::super::{configured_swift_project, NoMistakesConfig};
use super::{relative_slash_path, Path, PathBuf, SwiftOwners, SwiftPackageFacts};
pub(super) struct Rule {
    target: String,
    filter: ProjectTestFilter,
    prefix: PathBuf,
}

pub(super) fn policies(
    root: &Path,
    config: &NoMistakesConfig,
    package: &SwiftPackageFacts,
) -> Vec<Rule> {
    let swift = &config.tests.swift;
    let mut rules = Vec::new();
    for target in package
        .targets
        .values()
        .filter(|t| t.guessed_root && t.is_test)
    {
        let Some(policy) = swift.projects.get(&target.name).and_then(|policy| {
            configured_swift_project(root, &target.name, policy, &swift.packages)
        }) else {
            continue;
        };
        if !policy.config.as_ref().is_some_and(|key| {
            no_mistakes_invocation::RepoPath::resolve_os_path(root, key) == package.package_root
        }) {
            continue;
        }
        for pattern in &policy.include {
            let Ok(filter) =
                ProjectTestFilter::from_patterns(std::slice::from_ref(pattern), &policy.exclude)
            else {
                continue;
            };
            let literal = pattern
                .split('/')
                .take_while(|part| !part.contains(['*', '?', '[', '{']))
                .collect::<Vec<_>>()
                .join("/");
            let prefix = no_mistakes_invocation::RepoPath::resolve_os_path(root, &literal);
            rules.push(Rule {
                target: target.name.clone(),
                filter,
                prefix,
            });
        }
    }
    rules
}

pub(super) fn replacement(
    root: &Path,
    file: &Path,
    package: &SwiftPackageFacts,
    owners: &SwiftOwners,
    rules: &[Rule],
) -> Option<Vec<String>> {
    let owner = owners
        .get(file)
        .and_then(|(name, _)| package.targets.get(name));
    if owner.is_some_and(|t| !t.guessed_root) {
        return None;
    }
    let rel = relative_slash_path(root, file);
    // Only a literal prefix at least as specific as the conventional root
    // can displace a guess. A package-wide filter cannot establish ownership.
    let matches = rules.iter().filter(|rule| rule.filter.is_match(&rel));
    let mut best = None;
    let mut names = Vec::new();
    for rule in matches {
        if owner.is_some_and(|target| !target.roots.iter().any(|dir| rule.prefix.starts_with(dir)))
        {
            continue;
        }
        let depth = Some(rule.prefix.components().count());
        if depth > best {
            names.clear();
            best = depth;
        }
        if depth == best {
            names.push(rule.target.clone());
        }
    }
    names.dedup();
    (!names.is_empty()).then_some(names)
}
