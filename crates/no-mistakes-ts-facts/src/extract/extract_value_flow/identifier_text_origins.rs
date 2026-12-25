use super::{
    retained_parts, scalar_literal, BindingOrigins, BindingPattern, FxHashMap, ImportCollector,
    TextOrigin, TextOrigins,
};

impl ImportCollector {
    /// `const { limit = 20 } = options`: the literal default of each name, which
    /// the value alone does not tell from a computed one.
    pub(in crate::extract) fn note_default_origins(
        &mut self,
        pattern: &BindingPattern<'_>,
        at: u32,
    ) {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return;
        };
        for property in &object.properties {
            let BindingPattern::AssignmentPattern(assignment) = &property.value else {
                continue;
            };
            let BindingPattern::BindingIdentifier(identifier) = &assignment.left else {
                continue;
            };
            if !scalar_literal(&assignment.right) {
                continue;
            }
            let scope = self
                .callee_binding_scope(identifier.name.as_str())
                .unwrap_or(0);
            let literal = TextOrigin {
                literal: true,
                ..Default::default()
            };
            self.text_origins
                .bindings
                .entry(scope)
                .or_default()
                .entry(identifier.name.to_string())
                .or_default()
                .insert(
                    at,
                    retained_parts(vec![None, Some(literal)]).unwrap_or_default(),
                );
        }
    }
}

impl TextOrigins {
    pub fn identifier_scalars(&self) -> Option<Self> {
        let mut bindings: BindingOrigins = FxHashMap::default();
        for (scope, names) in &self.bindings {
            for (name, declarations) in names {
                for (at, origin) in declarations {
                    if let Some(origin) = scalar(origin) {
                        bindings
                            .entry(*scope)
                            .or_default()
                            .entry(name.clone())
                            .or_default()
                            .insert(*at, origin);
                    }
                }
            }
        }
        let arguments: FxHashMap<_, _> = self
            .arguments
            .iter()
            .filter_map(|(span, args)| {
                let origin = args.first()?.as_ref()?;
                if origin.parts.is_empty() {
                    return None;
                }
                Some((*span, vec![Some(scalar(origin)?)]))
            })
            .collect();
        (!bindings.is_empty() || !arguments.is_empty()).then_some(Self {
            arguments,
            bindings,
        })
    }
}

fn scalar(origin: &TextOrigin) -> Option<TextOrigin> {
    if origin.literal {
        return Some(TextOrigin {
            literal: true,
            ..Default::default()
        });
    }
    retained_parts(
        origin
            .parts
            .iter()
            .map(|part| part.as_ref().and_then(scalar))
            .collect(),
    )
}
