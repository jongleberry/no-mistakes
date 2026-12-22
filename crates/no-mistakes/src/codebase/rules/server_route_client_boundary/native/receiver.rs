//! A missing binding is never evidence that a call is unrelated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Receiver {
    Known,
    Unrelated,
    Unresolved,
}

impl Receiver {
    pub(super) fn classify(known: bool, declared: bool) -> Self {
        match (known, declared) {
            (true, _) => Self::Known,
            (false, true) => Self::Unrelated,
            (false, false) => Self::Unresolved,
        }
    }
}

use std::collections::{HashMap, HashSet};

#[derive(Clone, Default)]
pub(super) struct Declarations {
    members: HashMap<String, HashMap<String, Option<String>>>,
    bases: HashMap<String, String>,
}

impl Declarations {
    pub(super) fn add(&mut self, owner: &str, name: &str, ty: &str) {
        let entries = self.members.entry(owner.to_owned()).or_default();
        entries
            .entry(name.to_owned())
            .and_modify(|previous| {
                if previous.as_deref() != Some(ty) {
                    *previous = None;
                }
            })
            .or_insert_with(|| Some(ty.to_owned()));
    }

    pub(super) fn declare(&mut self, name: &str) {
        self.members.entry(name.to_owned()).or_default();
    }

    pub(super) fn has_type(&self, name: &str) -> bool {
        self.members.contains_key(name)
    }

    pub(super) fn base(&self, name: &str) -> Option<&str> {
        self.bases.get(name).map(String::as_str)
    }

    pub(super) fn inherit(&mut self, owner: &str, base: &str) {
        self.bases.insert(owner.to_owned(), base.to_owned());
    }

    pub(super) fn member<'a>(&'a self, mut owner: &'a str, name: &str) -> Option<&'a str> {
        let mut seen = HashSet::new();
        while seen.insert(owner) {
            if let Some(ty) = self.members.get(owner).and_then(|fields| fields.get(name)) {
                return ty.as_deref();
            }
            owner = self.bases.get(owner)?;
        }
        None
    }
}

impl Receiver {
    pub(super) fn report(
        self,
        errors: &mut Vec<(usize, String)>,
        line: usize,
        what: impl FnOnce() -> String,
    ) -> bool {
        match self {
            Self::Known => true,
            Self::Unrelated => false,
            Self::Unresolved => {
                errors.push((line, format!("unresolved {} at line {line}", what())));
                false
            }
        }
    }
}

// Inspect syntax nodes so comments and strings cannot enable receiver diagnostics.
pub(super) fn mentions_client(root: tree_sitter::Node<'_>, source: &str, swift: bool) -> bool {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        let name = match node.kind() {
            "identifier" | "type_identifier" | "simple_identifier" | "using_directive" => {
                &source[node.byte_range()]
            }
            _ => "",
        };
        let matches = if swift {
            name == "URLSession"
        } else {
            matches!(
                name,
                "HttpClient" | "IHttpClientFactory" | "using System.Net.Http;" | "global using System.Net.Http;"
            )
        };
        if matches {
            return true;
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}
