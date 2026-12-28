type Owner<'a> = (&'a Path, String);

impl<'a> Lookup<'a, '_> {
    fn base(&self, path: &Path, base: &str) -> Option<(PathBuf, String)> {
        let Some((module, class)) = base.rsplit_once('.') else {
            return imported_fixture(path, base, self.facts, self.modules, self.names);
        };
        let (local, suffix) = module.split_once('.').unwrap_or((module, ""));
        let mut module = self.names.get(path)?.aliases.get(local)?.clone();
        if !suffix.is_empty() {
            module.push('.');
            module.push_str(suffix);
        }
        declaration(
            self.facts,
            self.names,
            self.modules,
            path,
            &[module],
            class,
            false,
        )
    }

    // A factory call is evidence only. Resolve the assignment and the
    // function separately, since either can live in another module.
    fn factory_values(
        &self,
        path: &Path,
        base: &str,
        name: &str,
        attribute: bool,
    ) -> Option<(&Path, &[u32])> {
        let (source, binding) =
            if let Some((module, original)) = self.names.get(path)?.bindings.get(base) {
                let source = imported_file(self.facts, self.modules, self.names, path, module)?;
                (source.as_path(), original.as_str())
            } else {
                (path, base)
            };
        let factory = self
            .fixtures
            .get(source)?
            .receivers
            .factory_calls
            .get(binding)?;
        let imported = self.base(source, factory);
        let (source, function) = imported
            .as_ref()
            .map_or((source, factory), |(p, f)| (p.as_path(), f));
        let (provider, file) = self.fixtures.get_key_value(source)?;
        let receivers = &file.receivers;
        let class = receivers.classes.get(receivers.factories.get(function)?)?;
        let values = if attribute {
            &class.attributes
        } else {
            &class.returns
        };
        Some((provider, values.get(name)?))
    }

    // Compute each base order before its subclasses without recursing on
    // user input. A cyclic base cannot contribute an order to its parent.
    fn classes(&mut self, source: &'a Path, class: &str) -> std::sync::Arc<[Owner<'a>]> {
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
                if let [base] = bases.as_slice() {
                    order.extend_from_slice(&self.orders[base]);
                    self.orders.insert(owner, order.into());
                    continue;
                }
                let mut lists: Vec<_> = bases
                    .iter()
                    .filter_map(|base| self.orders.get(base).map(AsRef::as_ref))
                    .collect();
                lists.push(&bases);
                merge_bases(&mut order, lists);
                self.orders.insert(owner, order.into());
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
                    if let Some((provider, original)) = self.base(path, base) {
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
    // Count tail occurrences once. Repeated scans of every remaining
    // ancestor made even a single inheritance chain cubic.
    let mut tails = BTreeMap::new();
    for entry in lists.iter().flat_map(|list| list.iter().skip(1)) {
        *tails.entry(entry).or_insert(0usize) += 1;
    }
    while let Some(next) = lists
        .iter()
        .filter_map(|list| list.first())
        .find(|head| tails.get(*head).copied().unwrap_or_default() == 0)
        .cloned()
    {
        for list in &mut lists {
            if list.first() == Some(&next) {
                *list = &list[1..];
                if let Some(count) = list.first().and_then(|head| tails.get_mut(head)) {
                    *count -= 1;
                }
            }
        }
        order.push(next);
    }
}
