/// The members that a file or symbol reads from an exported name. `None` marks a
/// name that is used whole; a name without an entry was not followed.
type NamespaceMembers = FxHashMap<(NodeId, NodeId), Option<BTreeSet<String>>>;

/// One use of an exported name that may be a namespace.
struct NamespaceUse<'a> {
    caller: Option<&'a str>,
    file: &'a Path,
    symbol: &'a str,
    read: NamespaceRead<'a>,
}

#[derive(Clone, Copy, PartialEq)]
enum NamespaceRead<'a> {
    /// The name is exported again, or it only starts a longer name.
    Nothing,
    /// `price`, or `pricing.price` for a namespace in a namespace.
    Member(&'a str),
    /// The name is destructured, passed on or indexed.
    Whole,
}

/// The uses of the names that may be exported namespaces, in a file that does not
/// use each of them whole.
fn namespace_uses<'a>(
    file: &'a crate::codebase::ts_source::facts::TsFileFacts,
    imported_symbols: &'a HashMap<String, ImportedSymbolTarget>,
    namespace_imports: &'a HashMap<String, ImportedSymbolTarget>,
    facts: &dyn TsFactLookup,
) -> Vec<NamespaceUse<'a>> {
    let mut objects = file.receiver_dispatch.objects.iter().copied().peekable();
    let references = file.symbol_references().iter().enumerate();
    let mut uses: Vec<_> = references
        .filter_map(|(index, reference)| {
            let no_use = objects.next_if_eq(&index).is_some();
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
                read: match member {
                    _ if no_use => NamespaceRead::Nothing,
                    Some(member) => NamespaceRead::Member(member),
                    None => NamespaceRead::Whole,
                },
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
    let mut in_part = uses.iter().filter(|name| name.read != NamespaceRead::Whole);
    if in_part.any(&mut may_be_namespace) {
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
        match (name.read, read.as_mut()) {
            (NamespaceRead::Whole, _) => *read = None,
            (NamespaceRead::Member(member), Some(members)) => {
                members.insert(member.to_string());
            }
            _ => {}
        }
    }
}
