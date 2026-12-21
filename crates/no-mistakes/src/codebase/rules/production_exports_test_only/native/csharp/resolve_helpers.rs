use crate::codebase::dotnet::csharp_exports::{CSharpExportFacts, CSharpVis};
use crate::codebase::dotnet::DotnetFactMap;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct DeclKey {
    pub(super) project: PathBuf,
    pub(super) namespace: String,
    pub(super) name: String,
}

pub(super) struct MergedDecl {
    pub(super) locations: Vec<(PathBuf, usize)>,
    pub(super) vis: CSharpVis,
    pub(super) is_entrypoint: bool,
}

#[derive(Default)]
pub(super) struct CSharpIndex {
    pub(super) decls: BTreeMap<DeclKey, MergedDecl>,
    pub(super) by_name: HashMap<String, Vec<DeclKey>>,
    pub(super) ivt_by_project: HashMap<PathBuf, HashSet<String>>,
    pub(super) global_usings: HashMap<PathBuf, BTreeSet<String>>,
    pub(super) global_aliases: HashMap<PathBuf, HashMap<String, String>>,
}

pub(super) fn build_index(
    ctx: &NativeContext<'_>,
    facts: &DotnetFactMap,
    parsed: &BTreeMap<PathBuf, (PathBuf, &CSharpExportFacts)>,
) -> CSharpIndex {
    let mut idx = CSharpIndex::default();
    for (proj_path, proj) in &facts.projects {
        idx.global_usings
            .entry(proj_path.clone())
            .or_default()
            .extend(proj.usings.iter().cloned());
        if let Ok(xml) = ctx.sources.read_path(proj_path) {
            extract_csproj_ivt(&xml, idx.ivt_by_project.entry(proj_path.clone()).or_default());
        }
    }
    for (file, (proj, pf)) in parsed {
        idx.ivt_by_project
            .entry(proj.clone())
            .or_default()
            .extend(pf.internals_visible_to.iter().cloned());
        for (ns, is_global) in &pf.usings {
            if *is_global {
                idx.global_usings.entry(proj.clone()).or_default().insert(ns.clone());
            }
        }
        for (alias, rhs, is_global) in &pf.aliases {
            if *is_global {
                idx.global_aliases
                    .entry(proj.clone())
                    .or_default()
                    .insert(alias.clone(), rhs.clone());
            }
        }
        for d in &pf.decls {
            let key = DeclKey {
                project: proj.clone(),
                namespace: d.namespace.clone(),
                name: d.name.clone(),
            };
            idx.decls
                .entry(key.clone())
                .and_modify(|m| {
                    m.locations.push((file.clone(), d.line));
                    if d.vis == CSharpVis::Public {
                        m.vis = CSharpVis::Public;
                    }
                    m.is_entrypoint |= d.is_entrypoint;
                })
                .or_insert_with(|| {
                    idx.by_name.entry(d.name.clone()).or_default().push(key);
                    MergedDecl {
                        locations: vec![(file.clone(), d.line)],
                        vis: d.vis,
                        is_entrypoint: d.is_entrypoint,
                    }
                });
        }
    }
    idx
}

pub(super) fn resolve_qualified(
    q: &str,
    decls: &BTreeMap<DeclKey, MergedDecl>,
    by_name: &HashMap<String, Vec<DeclKey>>,
    visible: &impl Fn(&DeclKey, &MergedDecl) -> bool,
) -> Vec<DeclKey> {
    let (ns, name) = q.rsplit_once('.').unwrap_or(("", q));
    let Some(candidates) = by_name.get(name) else {
        return Vec::new();
    };
    candidates
        .iter()
        .filter(|k| k.namespace == ns && decls.get(k).is_some_and(|m| visible(k, m)))
        .cloned()
        .collect()
}

pub(super) fn transitive_project_refs(facts: &DotnetFactMap) -> HashMap<PathBuf, HashSet<PathBuf>> {
    let mut out = HashMap::new();
    for proj in facts.projects.keys() {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([proj.clone()]);
        while let Some(cur) = queue.pop_front() {
            if let Some(meta) = facts.projects.get(&cur) {
                for dep in &meta.project_references {
                    if seen.insert(dep.clone()) {
                        queue.push_back(dep.clone());
                    }
                }
            }
        }
        out.insert(proj.clone(), seen);
    }
    out
}

pub(super) fn is_affected_by_broken(
    key: &DeclKey,
    vis: CSharpVis,
    facts: &DotnetFactMap,
    ivt_by_project: &HashMap<PathBuf, HashSet<String>>,
    closures: &HashMap<PathBuf, HashSet<PathBuf>>,
    broken: &BTreeSet<PathBuf>,
) -> bool {
    if broken.contains(&key.project) {
        return true;
    }
    broken.iter().any(|b| {
        if !closures.get(b).is_some_and(|deps| deps.contains(&key.project)) {
            return false;
        }
        match vis {
            CSharpVis::Public => true,
            CSharpVis::Internal => facts.projects.get(b).is_some_and(|meta| {
                ivt_by_project
                    .get(&key.project)
                    .is_some_and(|friends| friends.contains(meta.assembly_name.as_str()))
            }),
        }
    })
}

fn extract_csproj_ivt(xml: &str, out: &mut HashSet<String>) {
    let mut rest = xml;
    while let Some(pos) = rest.find("<InternalsVisibleTo") {
        rest = &rest[pos + 19..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        if let Some(inc) = tag.find("Include=") {
            let after = &tag[inc + 8..];
            let quote = after.chars().next().unwrap_or('"');
            if let Some(val) = after.strip_prefix(quote).and_then(|s| s.split(quote).next()) {
                if !val.trim().is_empty() {
                    out.insert(val.trim().to_owned());
                }
            }
        }
    }
}
