use super::view::{Facts, View};
use crate::codebase::native_contracts::TypePart;
use crate::fx::{FxHashMap, FxHashSet};

type Hints<'a> = FxHashMap<&'a str, &'static str>;

// Namespace imports belong to the part declaring a base, even across partial files.
// The export projection separates namespace imports from aliases and static imports.
type Imports<'a> = &'a [(String, bool)];

#[derive(Default)]
struct Catalog<'a> {
    parts: FxHashMap<&'a str, Vec<(&'a TypePart, Imports<'a>)>>,
}

impl<'a> Catalog<'a> {
    fn add(&mut self, parts: &'a [TypePart], imports: Imports<'a>) {
        for part in parts {
            let key = part.identity.as_str();
            self.parts.entry(key).or_default().push((part, imports));
        }
    }

    fn resolve(&self, owner: &str, base: &str, imports: Imports<'_>) -> Option<&'a str> {
        let mut scope = owner;
        while let Some((parent, _)) = scope.rsplit_once('.') {
            if let Some((key, _)) = self
                .parts
                .get_key_value(format!("{parent}.{base}").as_str())
            {
                return Some(key);
            }
            scope = parent;
        }
        if let Some((key, _)) = self.parts.get_key_value(base) {
            return Some(key);
        }
        let mut matches = imports.iter().filter_map(|(ns, _)| {
            self.parts
                .get_key_value(format!("{ns}.{base}").as_str())
                .map(|(key, _)| *key)
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    // Walk each queried owner once. Extension declarations and partial parts
    // contribute bases even when they contain none of the queried members.
    fn hints(&self, local: &'a [TypePart], swift: bool) -> Hints<'a> {
        let mut hints = Hints::default();
        for part in local.iter().filter(|p| !p.members.is_empty()) {
            let mut pending = vec![part.identity.as_str()];
            let mut seen = FxHashSet::default();
            let mut required = FxHashSet::default();
            let mut unknown = false;
            while let Some(key) = pending.pop() {
                if !seen.insert(key) {
                    continue;
                }
                let pieces = &self.parts[key];
                // An extension of an imported protocol does not supply its requirements.
                if key != part.identity && pieces.iter().all(|(p, _)| p.extension) {
                    unknown = true;
                }
                if key != part.identity && pieces.iter().any(|(p, _)| p.contract) {
                    required.extend(
                        pieces
                            .iter()
                            .flat_map(|(p, _)| p.members.iter().map(String::as_str)),
                    );
                }
                for (piece, imports) in pieces {
                    for base in &piece.bases {
                        if let Some(parent) = self.resolve(key, base, imports) {
                            pending.push(parent);
                        } else if swift
                            && matches!(
                                base.strip_prefix("Swift.").unwrap_or(base),
                                "Codable" | "Encodable" | "Decodable"
                            )
                        {
                            for field in &part.stored {
                                hints.insert(field.as_str(), "swift-codable");
                            }
                        } else if !swift || !matches!(base.as_str(), "Sendable" | "Swift.Sendable")
                        {
                            // Swift's marker protocol has no requirements. Resolve a
                            // locally declared protocol of the same name first.
                            unknown = true;
                        }
                    }
                }
            }
            for member in &part.members {
                if required.contains(member.as_str()) {
                    hints.entry(member).or_insert(if swift {
                        "swift-protocol"
                    } else {
                        "csharp-interface"
                    });
                } else if unknown {
                    hints.entry(member).or_insert("unresolved-base");
                }
            }
        }
        hints
    }
}

pub(super) fn collect(view: &View) -> Hints<'_> {
    match &view.facts {
        Facts::Swift(facts) => {
            let file = &facts.files[&view.abs_file];
            let mut hints = Hints::default();
            let mut targets = facts
                .packages
                .iter()
                .flat_map(|p| p.targets.values())
                .filter(|t| t.members.contains(&view.abs_file))
                .peekable();
            if targets.peek().is_none() {
                let mut catalog = Catalog::default();
                catalog.add(&file.exports.contracts, &[]);
                return catalog.hints(&file.exports.contracts, true);
            }
            for target in targets {
                let mut target_catalog = Catalog::default();
                for other in target
                    .members
                    .iter()
                    .filter_map(|path| facts.files.get(path))
                {
                    target_catalog.add(&other.exports.contracts, &[]);
                }
                hints.extend(target_catalog.hints(&file.exports.contracts, true));
            }
            hints
        }
        Facts::Dotnet(facts) => {
            let file = &facts.files[&view.abs_file];
            let mut catalog = Catalog::default();
            let scope = crate::codebase::dependencies::graph::dotnet_file_scope(facts, file);
            catalog.add(&file.visibility.contracts, &file.exports.usings);
            // Only parts in this compilation can add bases to a queried type.
            // Referenced assemblies can supply the interfaces it implements.
            for project in &scope {
                if let Some(paths) = facts.files_by_project.get(project) {
                    for other in paths
                        .iter()
                        .filter(|p| **p != file.path)
                        .filter_map(|p| facts.files.get(p))
                    {
                        for part in &other.visibility.contracts {
                            if file.project.as_ref() == Some(project) || part.contract {
                                catalog.add(std::slice::from_ref(part), &other.exports.usings);
                            }
                        }
                    }
                }
            }
            catalog.hints(&file.visibility.contracts, false)
        }
        _ => Hints::default(),
    }
}
