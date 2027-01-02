enum RawFixtureDecl<'b, 'a> {
    Alias(&'b oxc_ast::ast::TSType<'a>),
    Interface(&'b oxc_ast::ast::TSInterfaceDeclaration<'a>),
}

fn push_type_literal_fixtures(
    members: &[oxc_ast::ast::TSSignature<'_>],
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
    out: &mut FixtureList,
) {
    for member in members {
        let oxc_ast::ast::TSSignature::TSPropertySignature(sig) = member else {
            continue;
        };
        let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&sig.key) else {
            continue;
        };
        let Some(kind) = sig
            .type_annotation
            .as_ref()
            .and_then(|ann| kind_of(&ann.type_annotation))
        else {
            continue;
        };
        out.push((name.to_string(), kind));
    }
}

fn resolve_raw_fixture_decl<'a>(
    name: &'a str,
    raw: &HashMap<&'a str, Vec<RawFixtureDecl<'_, 'a>>>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
    visiting: &mut HashSet<&'a str>,
    memo: &mut HashMap<&'a str, FixtureList>,
) -> FixtureList {
    if let Some(cached) = memo.get(name) {
        return cached.clone();
    }
    let Some(decls) = raw.get(name) else {
        return Vec::new();
    };
    if !visiting.insert(name) {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for decl in decls {
        match decl {
            RawFixtureDecl::Alias(ty) => {
                collect_raw_type_fixtures(ty, raw, kind_of, visiting, memo, &mut entries);
            }
            RawFixtureDecl::Interface(iface) => {
                let mut inherited = Vec::new();
                for heritage in &iface.extends {
                    if let oxc_ast::ast::TSTypeName::IdentifierReference(id) = &heritage.type_name {
                        let parent = resolve_raw_fixture_decl(
                            id.name.as_str(),
                            raw,
                            kind_of,
                            visiting,
                            memo,
                        );
                        inherited = merge_fixtures(inherited, parent);
                    }
                }
                let mut own = Vec::new();
                push_type_literal_fixtures(&iface.body.body, kind_of, &mut own);
                entries = merge_fixtures(entries, merge_fixtures(inherited, own));
            }
        }
    }
    visiting.remove(name);
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries.dedup_by(|a, b| a.0 == b.0);
    if !entries.is_empty() {
        memo.insert(name, entries.clone());
    }
    entries
}

fn collect_raw_type_fixtures<'a>(
    ty: &oxc_ast::ast::TSType<'_>,
    raw: &HashMap<&'a str, Vec<RawFixtureDecl<'_, 'a>>>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
    visiting: &mut HashSet<&'a str>,
    memo: &mut HashMap<&'a str, FixtureList>,
    out: &mut FixtureList,
) {
    use oxc_ast::ast::{TSType, TSTypeName};
    match ty {
        TSType::TSTypeLiteral(lit) => push_type_literal_fixtures(&lit.members, kind_of, out),
        TSType::TSTypeReference(tr) => {
            if let TSTypeName::IdentifierReference(id) = &tr.type_name {
                if let Some((&key, _)) = raw.get_key_value(id.name.as_str()) {
                    let resolved = resolve_raw_fixture_decl(key, raw, kind_of, visiting, memo);
                    *out = merge_fixtures(std::mem::take(out), resolved);
                }
            }
        }
        TSType::TSIntersectionType(inter) => {
            for part in &inter.types {
                collect_raw_type_fixtures(part, raw, kind_of, visiting, memo, out);
            }
        }
        TSType::TSParenthesizedType(paren) => {
            collect_raw_type_fixtures(&paren.type_annotation, raw, kind_of, visiting, memo, out);
        }
        _ => {}
    }
}

fn collect_fixture_aliases<'a>(
    stmts: &[Statement<'a>],
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
) -> HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>> {
    use oxc_ast::ast::Declaration;
    let mut raw: HashMap<&'a str, Vec<RawFixtureDecl<'_, 'a>>> = HashMap::new();
    for stmt in stmts {
        let entry = match stmt {
            Statement::TSTypeAliasDeclaration(d) => Some((
                d.id.name.as_str(),
                RawFixtureDecl::Alias(&d.type_annotation),
            )),
            Statement::TSInterfaceDeclaration(d) => {
                Some((d.id.name.as_str(), RawFixtureDecl::Interface(d)))
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::TSTypeAliasDeclaration(d) => Some((
                    d.id.name.as_str(),
                    RawFixtureDecl::Alias(&d.type_annotation),
                )),
                Declaration::TSInterfaceDeclaration(d) => {
                    Some((d.id.name.as_str(), RawFixtureDecl::Interface(d)))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some((name, decl)) = entry {
            raw.entry(name).or_default().push(decl);
        }
    }
    let mut aliases: HashMap<&'a str, FixtureList> = HashMap::new();
    let mut visiting = HashSet::new();
    let mut names: Vec<&'a str> = raw.keys().copied().collect();
    names.sort_unstable();
    for name in names {
        resolve_raw_fixture_decl(name, &raw, kind_of, &mut visiting, &mut aliases);
    }
    aliases
}
