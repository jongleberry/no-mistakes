//! What an expression refers to, as far as imports go.

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    /// A whole module object: `import * as ns`, `require()`, `await import()`.
    Module(String),
    /// A named or default export of a module.
    Export(String, String),
    /// A member of a module that cannot be named from this file.
    UnknownMember(String),
    /// Something inside an imported value, which names no export.
    Nested,
    /// One of several things, so none of them is proven. Built by
    /// [`Origin::either`]; an empty one is a cycle of names nothing fills.
    Either(Vec<Origin>),
    /// Declared here, global, or anything else that no import names.
    Other,
}

impl Origin {
    /// One of `origins`, flat, sorted and without repeats, so that a value has
    /// one spelling however it was reached and stops growing in a cycle.
    pub(super) fn either(origins: Vec<Origin>) -> Origin {
        let mut flat = Vec::new();
        for origin in origins {
            match origin {
                Self::Either(inner) => flat.extend(inner),
                other => flat.push(other),
            }
        }
        flat.sort();
        flat.dedup();
        Self::Either(flat)
    }

    pub(super) fn is_imported(&self) -> bool {
        match self {
            Self::Other => false,
            Self::Either(origins) => origins.iter().any(Self::is_imported),
            _ => true,
        }
    }

    /// The member `name` (`None`: a computed one) of this value.
    pub(super) fn member(self, name: Option<&str>) -> Origin {
        match (self, name) {
            (Self::Module(module), Some(name)) => Self::Export(module, name.to_string()),
            (Self::Module(module), None) => Self::UnknownMember(module),
            // A default export object may or may not carry the named export.
            (Self::Export(module, export), Some(name)) if export == "default" => {
                Self::either(vec![Self::Export(module, name.to_string()), Self::Other])
            }
            (Self::Export(module, export), None) if export == "default" => {
                Self::either(vec![Self::UnknownMember(module), Self::Other])
            }
            (Self::Export(..) | Self::UnknownMember(_) | Self::Nested, _) => Self::Nested,
            (Self::Either(origins), name) => Self::either(
                origins
                    .into_iter()
                    .map(|origin| origin.member(name))
                    .collect(),
            ),
            (Self::Other, _) => Self::Other,
        }
    }
}
