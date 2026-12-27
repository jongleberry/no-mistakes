/// Undecided file pairs and the names that leave them open. A pair can repeat.
pub(crate) fn rust_name_gaps(facts: &LangFactMap) -> Vec<NameGap> {
    let index = GapIndex::new(facts, EdgeKind::RustUse);
    let each = |(id, source)| file_name_gaps(facts, &index, id, source);
    let mut gaps: Vec<_> = index
        .files
        .par_iter()
        .enumerate()
        .flat_map_iter(each)
        .collect();
    for (file, members) in &facts.rust_members {
        gaps.extend(
            members
                .uncertain_items
                .iter()
                .map(|(target, name)| NameGap {
                    source: file.clone(),
                    target: target.clone(),
                    name: name.clone(),
                }),
        );
    }
    gaps
}

fn file_name_gaps(
    facts: &LangFactMap,
    index: &GapIndex<'_>,
    source_id: usize,
    source: &Declarer<'_>,
) -> Vec<NameGap> {
    let Some(packages) = source.packages.as_deref() else {
        return Vec::new();
    };
    let file = source.file;
    let imports = ReferenceImports::for_kind(EdgeKind::RustUse, file, facts);
    let mut candidates = index.candidates(file, &imports);
    candidates.retain(|&id| {
        let other = &index.files[id];
        id != source_id
            && !file.resolved_imports.contains(&other.file.path)
            && !file.named_imports.contains(&other.file.path)
            && reaches_package(facts, packages, other.packages.as_deref())
    });
    if candidates.is_empty() {
        return Vec::new();
    }
    let written = Written::new(facts, file);
    let mut gaps = Vec::new();
    for id in candidates {
        let other = &index.files[id];
        let mut first: Option<&str> = None;
        let mut linked = false;
        for name in other
            .file
            .declarations
            .iter()
            .map(String::as_str)
            .filter(|n| written.has_name(n))
        {
            if written.links(other.file, other.members, &imports, name) {
                linked = true;
                break;
            }
            if first.is_none_or(|prev| name < prev)
                && undecided(&written, other.file, other.members, &imports, name)
            {
                first = Some(name);
            }
        }
        if let Some(name) = (!linked).then_some(first).flatten() {
            gaps.push(NameGap {
                source: file.path.clone(),
                target: other.file.path.clone(),
                name: name.to_string(),
            });
        }
    }
    gaps
}
