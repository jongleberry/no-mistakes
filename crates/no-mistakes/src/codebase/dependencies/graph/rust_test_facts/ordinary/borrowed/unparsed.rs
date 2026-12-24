//! What is known of a file without a syntax tree.
use super::super::super::syntax::unexpanded::Unexpanded;
use super::super::ExternalPaths;
use std::collections::BTreeSet;

/// What a file that does not parse can take.
pub(in super::super) enum Unparsed {
    Tokens(Unexpanded),
    /// Not even tokens. Only the names of other files in the text count.
    Text(String),
}

impl ExternalPaths {
    pub(crate) fn unparsed(source: &str) -> Self {
        let unparsed = match Unexpanded::of_source(source) {
            Some(tokens) => Unparsed::Tokens(tokens),
            None => Unparsed::Text(source.to_string()),
        };
        Self {
            unparsed: Some(unparsed),
            ..Self::default()
        }
    }

    /// Adds the macros whose body takes a file, also through another macro.
    pub(crate) fn record_including_macros(&self, macros: &mut BTreeSet<String>) {
        let Some(tokens) = self.unexpanded() else {
            return;
        };
        let written = tokens.written.iter();
        let within = written.filter_map(|one| one.within.as_ref());
        macros.extend(within.map(|within| within.name.clone()));
        for call in &tokens.calls {
            if macros.contains(&call.name) {
                macros.extend(call.within.as_ref().map(|within| within.name.clone()));
            }
        }
    }

    pub(super) fn unexpanded(&self) -> Option<&Unexpanded> {
        match &self.unparsed {
            Some(Unparsed::Tokens(tokens)) => Some(tokens),
            _ => self.parsed().map(|parsed| &parsed.unexpanded),
        }
    }

    pub(super) fn text(&self) -> Option<&str> {
        match &self.unparsed {
            Some(Unparsed::Text(text)) => Some(text),
            _ => None,
        }
    }
}
