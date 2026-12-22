use crate::EmbeddedSqlReceiverEvidence;

pub(crate) trait AssignmentBinding<S>: Sized {
    fn annotation(raw: &str, scope: &S) -> Option<Self>;
    fn has_exact_driver_type(&self) -> bool;
    fn unknown_postgres() -> Self;
    fn into_unproven(self) -> Result<EmbeddedSqlReceiverEvidence, Self>;
    fn from_unproven(evidence: EmbeddedSqlReceiverEvidence) -> Self;
    fn type_tail(raw: &str) -> String;
}

pub(crate) fn merge_annotation<B, S>(binding: Option<B>, raw: Option<&str>, scope: &S) -> Option<B>
where
    B: AssignmentBinding<S>,
{
    let Some(raw) = raw else {
        return binding;
    };
    match binding {
        Some(binding) => match binding.into_unproven() {
            Ok(mut evidence) => {
                if evidence.has_factory_or_constructor_provenance {
                    if let Some(annotated) = B::annotation(raw, scope) {
                        return Some(annotated);
                    }
                }
                evidence.insert_type(&B::type_tail(raw));
                Some(B::from_unproven(evidence))
            }
            Err(binding) => Some(binding),
        },
        None => None,
    }
}

pub(crate) fn preserve_assignment_type<B, S>(
    prior_binding: Option<&B>,
    static_type: Option<&str>,
    binding: Option<B>,
    scope: &S,
) -> Option<B>
where
    B: AssignmentBinding<S>,
{
    let annotated = static_type.and_then(|raw| B::annotation(raw, scope));
    let inferred_unknown =
        static_type.is_none() && prior_binding.is_some_and(B::has_exact_driver_type);
    match binding {
        Some(binding) => match binding.into_unproven() {
            Ok(mut evidence) => {
                if evidence.has_factory_or_constructor_provenance {
                    if let Some(annotated) = annotated {
                        return Some(annotated);
                    }
                }
                if inferred_unknown {
                    return Some(B::unknown_postgres());
                }
                if let Some(raw) = static_type {
                    evidence.insert_type(&B::type_tail(raw));
                }
                Some(B::from_unproven(evidence))
            }
            Err(binding) => Some(binding),
        },
        None => {
            if inferred_unknown {
                return Some(B::unknown_postgres());
            }
            None
        }
    }
}
