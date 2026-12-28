type Owner<'a> = (&'a Path, String);

impl<'a> Lookup<'a, '_> {
    // Compute each base order before its subclasses without recursing on
    // user input. A cyclic base cannot contribute an order to its parent.
    fn classes(&mut self, source: &'a Path, class: &str) -> Vec<Owner<'a>> {
        let root = (source, class.to_owned());
        let mut pending = vec![(root.clone(), None::<Vec<Owner<'a>>>)];
        let mut seen = BTreeSet::new();
        while let Some((owner, bases)) = pending.pop() {
            if self.orders.contains_key(&owner) {
                continue;
            }
            if let Some(mut bases) = bases {
                // External and cyclic bases have no local fixture definitions to merge.
                bases.retain(|base| self.orders.contains_key(base));
                let mut order = vec![owner.clone()];
                let mut lists: Vec<_> = bases
                    .iter()
                    .filter_map(|base| self.orders.get(base).map(Vec::as_slice))
                    .collect();
                lists.push(&bases);
                merge_bases(&mut order, lists);
                self.orders.insert(owner, order);
                continue;
            }
            if !seen.insert(owner.clone()) {
                continue;
            }
            let (path, class) = &owner;
            let Some(info) = self
                .fixtures
                .get(*path)
                .and_then(|f| f.receivers.classes.get(class))
            else {
                continue;
            };
            let bases: Vec<_> = info
                .bases
                .iter()
                .map(|base| {
                    if let Some((provider, original)) =
                        imported_fixture(path, base, self.facts, self.modules, self.names)
                    {
                        if let Some((provider, _)) = self.names.get_key_value(&provider) {
                            return (provider.as_path(), original);
                        }
                    }
                    (*path, base.clone())
                })
                .collect();
            pending.push((owner, Some(bases.clone())));
            pending.extend(bases.into_iter().map(|base| (base, None)));
        }
        self.orders.get(&root).cloned().unwrap_or_default()
    }
}

// Python's C3 merge defers a shared ancestor until all subclasses that
// precede it have been visited, even when the first base inherits from it.
fn merge_bases<'a>(order: &mut Vec<Owner<'a>>, mut lists: Vec<&[Owner<'a>]>) {
    while let Some(next) = lists
        .iter()
        .filter_map(|list| list.first())
        .find(|head| {
            !lists
                .iter()
                .any(|list| list.get(1..).is_some_and(|tail| tail.contains(head)))
        })
        .cloned()
    {
        for list in &mut lists {
            if list.first() == Some(&next) {
                *list = &list[1..];
            }
        }
        order.push(next);
    }
}
