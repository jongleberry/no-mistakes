use super::{CallFingerprints, Span};
use no_mistakes_core::check_ratchet::fingerprint;
use std::collections::BTreeSet;

impl CallFingerprints {
    /// The fingerprint of one call and the ones that earlier versions stored for it.
    pub(in super::super) fn site(
        &self,
        span: Span,
        prefixes: &BTreeSet<String>,
        source: Option<&str>,
    ) -> (String, Vec<String>) {
        let with_prefixes = |call: &String| fingerprint(std::iter::once(call).chain(prefixes));
        let call = self.calls.get(&span).cloned().unwrap_or_else(|| {
            fingerprint(source.and_then(|text| text.get(span.0 as usize..span.1 as usize)))
        });
        // Recovered text already identifies a fixed value, so its spelling can change freely.
        match self.values.get(&span) {
            Some((call_and_values, dynamic)) if *dynamic || prefixes.is_empty() => {
                (with_prefixes(call_and_values), vec![with_prefixes(&call)])
            }
            _ => (with_prefixes(&call), Vec::new()),
        }
    }
}
