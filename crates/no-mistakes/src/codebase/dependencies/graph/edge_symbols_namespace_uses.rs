/// The members that a file or symbol reads from an exported name. `None` marks a
/// name that is used whole; a name without an entry was not followed.
type NamespaceMembers = FxHashMap<(NodeId, NodeId), Option<BTreeSet<String>>>;

/// One use of an exported name that may be a namespace.
struct NamespaceUse<'a> {
    caller: Option<&'a str>,
    file: &'a Path,
    symbol: &'a str,
    /// `price`, or `pricing.price` for a namespace in a namespace. `None` when
    /// the name is used whole: destructured, passed on or indexed.
    member: Option<&'a str>,
}

/// The uses of the names that may be exported namespaces, in a file that reads a
/// member of one.
fn namespace_uses<'a>(
    file: &'a crate::codebase::ts_source::facts::TsFileFacts,
    imported_symbols: &'a HashMap<String, ImportedSymbolTarget>,
    namespace_imports: &'a HashMap<String, ImportedSymbolTarget>,
    facts: &dyn TsFactLookup,
) -> Vec<NamespaceUse<'a>> {
    let mut objects = file.receiver_dispatch.objects.iter().copied().peekable();
    let references = file.symbol_references.iter().enumerate();
    let references = references.filter(|(index, _)| objects.next_if_eq(index).is_none());
    let mut uses: Vec<_> = references
        .filter_map(|(_, reference)| {
            let (local, member) = split_member(&reference.callee);
            let (file, symbol, member) = match imported_symbols.get(local) {
                Some(ImportedSymbolTarget::Symbol { file, symbol, .. }) => (file, &**symbol, member),
                Some(ImportedSymbolTarget::Node { .. }) => return None,
                None => {
                    let ImportedSymbolTarget::Symbol { file, .. } = namespace_imports.get(local)?
                    else {
                        return None;
                    };
                    let (symbol, member) = split_member(member?);
                    (file, symbol, member)
                }
            };
            Some(NamespaceUse {
                caller: reference.caller.as_deref(),
                file,
                symbol,
                member,
            })
        })
        .collect();
    let mut known: FxHashMap<(&Path, &str), bool> = fx_map();
    let mut may_be_namespace = |name: &NamespaceUse<'a>| {
        *known.entry((name.file, name.symbol)).or_insert_with(|| {
            let file = facts.get_ts_facts(name.file);
            namespace_source(file, name.symbol).is_some() || passes_on(file, name.symbol)
        })
    };
    let mut by_member = uses.iter().filter(|name| name.member.is_some());
    if by_member.any(&mut may_be_namespace) {
        uses.retain(may_be_namespace);
    } else {
        uses.clear();
    }
    uses
}

fn split_member(name: &str) -> (&str, Option<&str>) {
    name.split_once('.')
        .map_or((name, None), |(name, member)| (name, Some(member)))
}

/// Adds what `reader` reads in the given uses.
fn note_namespace_uses<'a>(
    reader: &NodeId,
    uses: impl Iterator<Item = &'a NamespaceUse<'a>>,
    members: &mut NamespaceMembers,
    interner: &PathInterner,
) {
    for name in uses {
        let target = NodeId::symbol_in(interner, name.file, name.symbol);
        let read = members
            .entry((reader.clone(), target))
            .or_insert_with(|| Some(BTreeSet::new()));
        match (name.member, read.as_mut()) {
            (Some(member), Some(members)) => {
                members.insert(member.to_string());
            }
            _ => *read = None,
        }
    }
}
