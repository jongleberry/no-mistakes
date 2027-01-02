//! A default applies before the next property lookup, in the binding's scope.
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, Parameter};

impl Parameter {
    pub(in super::super) fn project<'a>(
        &'a self,
        input: &'a ExprFact,
    ) -> Vec<(&'a ExprFact, bool)> {
        let mut sources = vec![(input, false)];
        let mut defaults = self.defaults.iter().peekable();
        for depth in 0..=self.path.len() {
            if let Some((_, fallback)) = defaults.next_if(|(at, _)| *at == depth) {
                let mut possible = false;
                sources.retain(|(value, _)| match value {
                    ExprFact::Undefined => {
                        possible = true;
                        false
                    }
                    ExprFact::Defined
                    | ExprFact::Null
                    | ExprFact::Object(_)
                    | ExprFact::FnRef(_) => true,
                    _ => {
                        possible = true;
                        true
                    }
                });
                if possible {
                    sources.push((fallback, true));
                }
            }
            if let Some(key) = self.path.get(depth) {
                for (value, _) in &mut sources {
                    *value = match (key, &**value) {
                        (Some(key), ExprFact::Object(props)) => props
                            .iter()
                            .rev()
                            .find(|(name, _)| key == name)
                            .map_or(&ExprFact::Undefined, |(_, value)| value),
                        _ => &ExprFact::Unknown,
                    };
                }
            }
        }
        sources
    }
}
