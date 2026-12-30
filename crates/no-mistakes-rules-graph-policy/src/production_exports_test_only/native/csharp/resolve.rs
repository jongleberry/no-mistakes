use super::resolve_helpers::{
    build_index, is_affected_by_broken, mention_active, resolve_qualified, transitive_project_refs,
    CSharpIndex, DeclKey, MergedDecl,
};
use crate::production_exports_test_only::native::NativeContext;
use no_mistakes_core::codebase::dotnet::csharp_exports::{CSharpExportFacts, CSharpRef, CSharpVis};
use no_mistakes_core::codebase::dotnet::DotnetFactMap;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct CSharpReport {
    pub(super) findings: Vec<(PathBuf, usize, String)>,
    pub(super) unanalyzable: Vec<(PathBuf, usize, String)>,
}

#[derive(Default)]
struct ConsumerSets {
    prod: HashSet<DeclKey>,
    test: HashSet<DeclKey>,
    same_file: HashSet<DeclKey>,
}

pub(super) fn analyze(
    ctx: &NativeContext<'_>,
    facts: &DotnetFactMap,
    parsed: &BTreeMap<PathBuf, (PathBuf, &CSharpExportFacts)>,
    broken_projects: &BTreeSet<PathBuf>,
) -> CSharpReport {
    let index = build_index(facts, parsed);
    let proj_closures = transitive_project_refs(facts);
    let mut sets = ConsumerSets::default();
    for (file, (proj, pf)) in parsed {
        let is_test = ctx.options.test(file);
        let project = facts.projects.get(proj);
        let asm = project.map_or("", |p| p.assembly_name.as_str());
        let defines = project.and_then(|p| p.defines.as_ref());
        sets.collect_file(
            &index,
            &proj_closures,
            file,
            proj,
            (asm, defines),
            pf,
            is_test,
        );
    }
    let mut report = CSharpReport::default();
    for (key, merged) in &index.decls {
        if merged.is_entrypoint
            || sets.prod.contains(key)
            || (ctx.options.ignore_exports_used_in_file && sets.same_file.contains(key))
            || is_affected_by_broken(
                key,
                merged.vis,
                facts,
                &index.ivt_by_project,
                &proj_closures,
                broken_projects,
            )
            || !sets.test.contains(key)
        {
            continue;
        }
        let platform_hit = merged.locations.iter().any(|(f, _)| {
            ctx.options
                .platform_exports()
                .get(f)
                .is_some_and(|names| names.contains(&key.name))
        });
        if platform_hit {
            continue;
        }
        if let Some((file, line)) = merged
            .locations
            .iter()
            .find(|(f, _)| ctx.options.production(f) && ctx.filter.is_match(f))
        {
            report
                .findings
                .push((file.clone(), *line, key.name.clone()));
        }
    }
    report
}

/// `using Alias = Lib;` makes `Alias.Widget` mean `Lib.Widget`.
fn expand_alias(qualified: &str, aliases: &HashMap<String, String>) -> String {
    let (first, rest) = qualified.split_once('.').unwrap_or((qualified, ""));
    match aliases.get(first) {
        Some(target) if !rest.is_empty() => format!("{target}.{rest}"),
        _ => qualified.to_owned(),
    }
}

impl ConsumerSets {
    #[expect(
        clippy::too_many_arguments,
        reason = "internal helper borrowing prepared C# index and per-file scope"
    )]
    fn collect_file(
        &mut self,
        idx: &CSharpIndex,
        proj_closures: &HashMap<PathBuf, HashSet<PathBuf>>,
        file: &Path,
        proj: &PathBuf,
        (consumer_asm, defines): (&str, Option<&BTreeSet<String>>),
        pf: &CSharpExportFacts,
        is_test: bool,
    ) {
        let mut usings: BTreeSet<String> = idx.global_usings.get(proj).cloned().unwrap_or_default();
        for (ns, _) in &pf.usings {
            usings.insert(ns.clone());
        }
        for ns in &pf.namespaces {
            let mut cur = ns.as_str();
            loop {
                usings.insert(cur.to_owned());
                match cur.rsplit_once('.') {
                    Some((parent, _)) => cur = parent,
                    None => break,
                }
            }
        }
        usings.insert(String::new());
        let mut aliases: HashMap<String, String> =
            idx.global_aliases.get(proj).cloned().unwrap_or_default();
        for (alias, rhs, _) in &pf.aliases {
            aliases.insert(alias.clone(), rhs.clone());
        }
        let visible = |key: &DeclKey, merged: &MergedDecl| -> bool {
            if key.project == *proj {
                return true;
            }
            if !proj_closures
                .get(proj)
                .is_some_and(|set| set.contains(&key.project))
            {
                return false;
            }
            match merged.vis {
                CSharpVis::Public => true,
                CSharpVis::Internal => idx
                    .ivt_by_project
                    .get(&key.project)
                    .is_some_and(|set| set.contains(consumer_asm)),
            }
        };
        let mut record = |key: &DeclKey| {
            let is_same = idx
                .decls
                .get(key)
                .is_some_and(|m| m.locations.iter().any(|(f, _)| f == file));
            if is_same && !is_test {
                self.same_file.insert(key.clone());
            } else if is_test {
                self.test.insert(key.clone());
            } else {
                self.prod.insert(key.clone());
            }
        };
        let compiled = |r: &&CSharpRef| mention_active(&r.conditions, defines);
        let qualified = pf
            .qualified_refs
            .iter()
            .filter(compiled)
            .map(|r| (expand_alias(&r.name, &aliases), r.arity));
        for (q, arity) in qualified.chain(pf.static_usings.iter().map(|q| (q.clone(), 0))) {
            for key in resolve_qualified(&q, arity, &idx.decls, &idx.by_name, &visible) {
                record(&key);
            }
        }
        for r in pf.bare_refs.iter().filter(compiled) {
            if let Some(target) = aliases.get(&r.name) {
                for key in resolve_qualified(target, 0, &idx.decls, &idx.by_name, &visible) {
                    record(&key);
                }
                continue;
            }
            let Some(candidates) = idx.by_name.get(&r.name) else {
                continue;
            };
            for key in candidates.iter().filter(|k| k.arity == r.arity) {
                let Some(merged) = idx.decls.get(key) else {
                    continue;
                };
                if usings.contains(&key.namespace) && visible(key, merged) {
                    record(key);
                }
            }
        }
    }
}
