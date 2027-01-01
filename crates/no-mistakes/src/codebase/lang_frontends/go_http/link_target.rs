type Candidate<'a> = (&'a Path, &'a GoExportedHelper);
type HelperIndex<'a> = HashMap<(PathBuf, String, Option<String>, String), Vec<Candidate<'a>>>;

fn helper_candidates<'a>(
    caller: &Path,
    call: &GoHelperCall,
    summaries: &'a BTreeMap<PathBuf, GoFileHttpSummary>,
    by_dir_pkg: &HelperIndex<'a>,
    facts: &LangFactMap,
) -> Option<Vec<Candidate<'a>>> {
    let caller_sum = summaries.get(caller)?;
    if let Some(alias) = &call.callee_pkg {
        let import_path = caller_sum.imports.get(alias)?;
        let files = facts.files_by_module.get(import_path)?;
        return Some(
            files
                .iter()
                .filter_map(|file| {
                    let (path, summary) = summaries.get_key_value(file)?;
                    let helper = summary
                        .helpers
                        .iter()
                        .find(|h| h.receiver_type == call.receiver_type && h.name == call.callee_name)?;
                    Some((path.as_path(), helper))
                })
                .collect(),
        );
    }
    let dir = caller.parent()?.to_path_buf();
    let pkg = caller_sum.package_name.as_ref()?;
    by_dir_pkg
        .get(&(dir, pkg.clone(), call.receiver_type.clone(), call.callee_name.clone()))
        .cloned()
}

fn is_forwarded_router(arg: &RouterState) -> bool {
    matches!(arg, RouterState::Parameter(..) | RouterState::Variadic(_))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slots {
    One(usize),
    // None means any element of the spread could carry the prefix.
    Spread {
        leading: usize,
        offset: Option<usize>,
    },
}

impl Slots {
    const ALL: Self = Self::Spread {
        leading: 0,
        offset: None,
    };

    fn contains(self, slot: usize) -> bool {
        match self {
            Self::One(i) => slot == i,
            Self::Spread { leading, offset } => slot
                .checked_sub(leading)
                .is_some_and(|i| offset.is_none_or(|expected| i == expected)),
        }
    }

    fn forward(self, index: usize, arg: &RouterState) -> Option<Self> {
        match arg {
            RouterState::Variadic(start) => {
                // Invert env::argument. Consecutive spreads preserve the element
                // offset, even when the fixed arguments change in a cycle.
                let offset = match self {
                    Self::One(i) => Some(i.checked_sub(*start)?),
                    Self::Spread { offset, .. } => offset,
                };
                Some(Self::Spread {
                    leading: index,
                    offset,
                })
            }
            RouterState::UnknownParameter => Some(Self::One(index)),
            _ => arg
                .slot()
                .filter(|&i| self.contains(i))
                .map(|_| Self::One(index)),
        }
    }
}

fn record_unresolved_call<'a>(
    facts: &mut LangFactMap,
    gaps: &mut Gaps,
    caller: &Path,
    call: &GoHelperCall,
    candidates: Vec<Candidate<'a>>,
    summaries: &'a BTreeMap<PathBuf, GoFileHttpSummary>,
    by_dir_pkg: &HelperIndex<'a>,
) {
    let name = match &call.callee_pkg {
        Some(pkg) => format!("{pkg}.{}", call.callee_name),
        None => call.callee_name.clone(),
    };
    let gap = (
        caller.to_owned(),
        call.line,
        format!(
            "Cannot resolve Go route registration call `{name}` on line {}. Mounted route prefixes may be missing.",
            call.line
        ),
    );
    // Follow possible handlers for diagnostics only. None of these edges
    // proves a mount. A relay can pass the group at a different position.
    let mut pending: Vec<_> = candidates
        .into_iter()
        .map(|target| (target, Slots::ALL))
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(((path, helper), slot)) = pending.pop() {
        if !seen.insert((path, &helper.receiver_type, &helper.name, slot)) {
            continue;
        }
        for (&index, routes) in &helper.routes {
            if slot.contains(index) {
                record_handlers(facts, std::slice::from_ref(&gap), path, routes);
            }
        }
        for next in &summaries[path].calls {
            let ok = next.caller_helper.as_ref().is_some_and(|(r, n)| {
                r == &helper.receiver_type && n == &helper.name
            });
            if !ok {
                continue;
            }
            let mut slots: Vec<_> = next
                .arguments
                .iter()
                .enumerate()
                .filter_map(|(i, arg)| slot.forward(i, arg))
                .collect();
            if next.mount_prefix.as_ref().is_some_and(|mp| slot.forward(super::env::RETURN_SLOT, mp).is_some()) {
                slots.push(Slots::One(super::env::RETURN_SLOT));
            }
            if slots.is_empty() {
                continue;
            }
            if let Some(file) = facts.files.get_mut(caller) {
                file.mount_relays
                    .entry(call.line)
                    .or_default()
                    .insert(path.to_owned());
            }
            let targets =
                helper_candidates(path, next, summaries, by_dir_pkg, facts).unwrap_or_default();
            for forwarded in slots {
                pending.extend(targets.iter().map(|&target| (target, forwarded)));
            }
        }
    }
    gaps.push(gap);
}

// An implicit import binds the package clause, even for a versioned path.
// Keep the path fallback for external packages with no source in this request.
fn bind_imports(summaries: &mut BTreeMap<PathBuf, GoFileHttpSummary>, facts: &LangFactMap) {
    let packages: HashMap<_, _> = facts
        .files_by_module
        .iter()
        .filter_map(|(module, files)| {
            let name = files
                .iter()
                .find_map(|file| summaries.get(file)?.package_name.clone())?;
            Some((module, name))
        })
        .collect();
    for summary in summaries.values_mut() {
        for module in summary.unaliased.drain(..) {
            let name = packages
                .get(&module)
                .cloned()
                .unwrap_or_else(|| module.rsplit('/').next().unwrap_or(&module).to_owned());
            summary.imports.entry(name).or_insert(module);
        }
    }
}

fn record_handlers(
    facts: &mut LangFactMap,
    gaps: &[(PathBuf, usize, String)],
    handler: &Path,
    routes: &[NativeRouteFact],
) {
    for (caller, line, _) in gaps {
        if let Some(file) = facts.files.get_mut(caller) {
            file.mount_handlers.entry(*line).or_default().extend(
                routes
                    .iter()
                    .map(|route| (handler.to_owned(), route.clone())),
            );
        }
    }
}
