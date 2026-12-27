use rust_test_facts::UnreadInclude;
// What code that compiles an unknown file could add to the uses of a name.
/// Whether `file` could reach a declaration of `target` once `include` takes it.
/// Where the file ends up is not known then, so neither is what its names mean:
/// a re-export, a glob or the code around an `include!` can bring each one in.
fn unread_use_can_be(
    facts: &LangFactMap,
    include: &UnreadInclude,
    file: &LangFileFacts,
    target: Option<&[&str]>,
) -> bool {
    let package = include.package_name.as_deref();
    // Any file in any package: that says nothing about this one.
    let anything = package.is_none() && include.ends_with.is_none();
    include.names.is_empty()
        && !anything
        && include.can_take(&file.path)
        && name_match(facts, package.as_ref().map(std::slice::from_ref), target) != NameMatch::Never
}

/// Whether `file` could use what `include` takes from `declaration`: the includer
/// calls such an item by its bare name, and so can a package that uses it.
fn unread_declaration_can_be(
    facts: &LangFactMap,
    include: &UnreadInclude,
    file: &LangFileFacts,
    declaration: &Path,
) -> bool {
    let package = include.package_name.as_deref();
    let anything = package.is_none() && include.ends_with.is_none();
    let user = compiling_packages(EdgeKind::RustUse, facts, file, &[]);
    include.names.is_empty()
        && !anything
        && include.can_take(declaration)
        && name_match(
            facts,
            user.as_deref(),
            package.as_ref().map(std::slice::from_ref),
        ) != NameMatch::Never
}

/// The files that use each name.
pub(crate) type FilesByName<'a> = crate::fx::FxHashMap<&'a str, Vec<&'a LangFileFacts>>;

fn unrestricted(one: &UnreadInclude) -> bool {
    one.ends_with.is_none() && one.names.is_empty()
}

/// Once every unrestricted include is in the warning union, only a restricted
/// include can add a new warning. Index the endpoints it could take.
#[derive(Default)]
pub(crate) struct RestrictedUses<'a> {
    #[cfg(feature = "test-instrumentation")]
    pub(crate) probes: std::cell::Cell<usize>,
    targets: BTreeSet<&'a Path>,
    users: FilesByName<'a>,
}

impl<'a> ReferenceFacts<'a> {
    pub(crate) fn restricted_uses(
        &self,
        reported: impl Fn(&UnreadInclude) -> bool,
    ) -> Option<RestrictedUses<'a>> {
        let Self::Lang(facts, ..) = self else {
            return None;
        };
        let unread = facts
            .unread_includes
            .iter()
            .filter(|one| one.failure.is_none());
        let mut restricted = Vec::new();
        for one in unread {
            if !unrestricted(one) {
                restricted.push(one);
            } else if !reported(one) {
                return None;
            }
        }
        let mut index = RestrictedUses::default();
        for file in facts.files.values() {
            if restricted.iter().any(|one| one.can_take(&file.path)) {
                index.targets.insert(&file.path);
                for name in &file.references {
                    index.users.entry(name).or_default().push(file);
                }
            }
        }
        Some(index)
    }

    /// For `possible_uses`. Empty when no include is unread.
    pub(crate) fn files_by_name(&self) -> FilesByName<'a> {
        let mut found = FilesByName::default();
        let Self::Lang(facts, ..) = self else {
            return found;
        };
        if facts.unread_includes.is_empty() {
            return found;
        }
        for file in facts.files.values() {
            for name in &file.references {
                found.entry(name.as_str()).or_default().push(file);
            }
        }
        found
    }

    /// The code that could add a use of `name` to the `known` ones, because it
    /// compiles a file that cannot be told: the declaration, or a file with that
    /// name.
    pub(crate) fn possible_uses(
        &self,
        declaration: &Path,
        name: &str,
        known: &BTreeSet<PathBuf>,
        by_name: &FilesByName<'_>,
        restricted: Option<&RestrictedUses<'_>>,
    ) -> Vec<&UnreadInclude> {
        let Self::Lang(facts, _, kind) = self else {
            return Vec::new();
        };
        let Some(named) = by_name.get(name) else {
            return Vec::new();
        };
        // The queries report a file that cannot be read on their own.
        let unread = facts.unread_includes.iter();
        let unread: Vec<_> = unread.filter(|one| one.failure.is_none()).collect();
        let Some(target) = facts.files.get(declaration) else {
            return Vec::new();
        };
        if !target.declarations.iter().any(|item| item == name) {
            return Vec::new();
        }
        let other =
            |file: &&&LangFileFacts| file.path != declaration && !known.contains(&file.path);
        let candidates = restricted.filter(|index| !index.targets.contains(declaration));
        let limited = candidates.map(|index| index.users.get(name).map_or(&[][..], Vec::as_slice));
        if !known.is_empty() && limited.is_some_and(|users| users.is_empty()) {
            return Vec::new();
        }
        let used = |by_user: &[UnreadInclude], by_target: &[UnreadInclude]| {
            #[cfg(feature = "test-instrumentation")]
            if let Some(index) = restricted {
                index.probes.set(index.probes.get() + 1);
            }
            let packages = compiling_packages(*kind, facts, target, by_target);
            let taken = by_target.iter().any(|one| one.can_take(declaration));
            let broad = by_user.iter().chain(by_target).any(unrestricted);
            let users = if broad {
                named.as_slice()
            } else {
                limited.unwrap_or(named)
            };
            users.iter().filter(other).any(|file| {
                let mut declaring = by_target.iter();
                if declaring.any(|one| unread_declaration_can_be(facts, one, file, declaration)) {
                    return true;
                }
                let mut unread_uses = by_user.iter();
                // Without either file, unread code changes nothing between the two.
                (taken || by_user.iter().any(|one| one.can_take(&file.path)))
                    && (reference_target_allowed(
                        *kind,
                        facts,
                        file,
                        target,
                        name,
                        (by_user, by_target),
                    ) || unread_uses
                        .any(|one| unread_use_can_be(facts, one, file, packages.as_deref())))
            })
        };
        // One that can take any file says little about a name that is used anyway:
        // then it must not have to take both the user and the declaration.
        let vague = |one: &UnreadInclude| !known.is_empty() && unrestricted(one);
        let alone = |one: &&UnreadInclude| {
            let one = std::slice::from_ref(*one);
            if vague(&one[0]) {
                used(one, &[]) || used(&[], one)
            } else {
                used(one, one)
            }
        };
        let check = |one: &&UnreadInclude| restricted.is_none() || !unrestricted(one);
        let found: Vec<_> = unread.iter().copied().filter(check).filter(alone).collect();
        if !found.is_empty() {
            return found;
        }
        // Two of them can be needed: for the declaration and for the user.
        // A single match suppresses the combined fallback, even when that
        // include has already been reported for another name.
        let reported = || unread.iter().any(|one| unrestricted(one) && alone(one));
        let clear: Vec<_> = unread.iter().copied().filter(|one| !vague(one)).collect();
        let both: Vec<_> = clear.iter().copied().cloned().collect();
        if used(&both, &both) && (restricted.is_none() || !reported()) {
            return clear;
        }
        Vec::new()
    }
}
