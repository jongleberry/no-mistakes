use super::{
    origin, retained_parts, scalar_literal, BindingOrigins, BindingPattern, Expression, FxHashMap,
    ImportCollector, TextOrigin, TextOrigins, ValueExpression,
};
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl ImportCollector {
    pub(in super::super) fn note_parameter_default_origin(
        &mut self,
        first: usize,
        initializer: &Expression<'_>,
        value: &ValueExpression,
    ) {
        let Some(origin) = origin(initializer, value) else {
            return;
        };
        for index in first..self.value_flow.parameters.len() {
            self.text_origins
                .parameter_defaults
                .insert(index, origin.clone());
        }
    }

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

pub(super) fn object_origin(
    object: &ObjectExpression<'_>,
    values: &FxHashMap<String, ValueExpression>,
    allow_spreads: bool,
) -> Option<TextOrigin> {
    let mut fields = FxHashMap::default();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            if allow_spreads && matches!(property, ObjectPropertyKind::SpreadProperty(_)) {
                continue;
            }
            fields.clear();
            continue;
        };
        if property.key.is_computed() {
            fields.clear();
            continue;
        }
        let Some(key) =
            crate::extract::extract_value_flow::write_targets::property_key(&property.key)
        else {
            fields.clear();
            continue;
        };
        let found = values.get(&key).and_then(|value| {
            let mut inner = value;
            let mut wraps = 0usize;
            if allow_spreads {
                while let ValueExpression::Either(left, _) = inner {
                    inner = left.as_ref();
                    wraps += 1;
                }
                if wraps > 0 && matches!(inner, ValueExpression::Scalar(_)) {
                    return None;
                }
            }
            let mut current = origin(&property.value, inner);
            for _ in 0..wraps {
                current = retained_parts(vec![current, None]);
            }
            current
        });
        if let Some(origin) = found {
            fields.insert(key, origin);
        } else {
            fields.remove(&key);
        }
    }
    (!fields.is_empty()).then_some(TextOrigin {
        fields,
        ..Default::default()
    })
}

impl TextOrigins {
    pub fn parameter_default(&self, index: usize) -> Option<&TextOrigin> {
        self.parameter_defaults.get(&index)
    }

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
        let parameter_defaults: FxHashMap<_, _> = self
            .parameter_defaults
            .iter()
            .filter_map(|(index, origin)| Some((*index, scalar(origin)?)))
            .collect();
        (!bindings.is_empty() || !arguments.is_empty() || !parameter_defaults.is_empty()).then_some(
            Self {
                arguments,
                bindings,
                parameter_defaults,
            },
        )
    }
}

fn scalar(origin: &TextOrigin) -> Option<TextOrigin> {
    if origin.literal {
        return Some(TextOrigin {
            literal: true,
            ..Default::default()
        });
    }
    let parts = retained_parts(
        origin
            .parts
            .iter()
            .map(|part| part.as_ref().and_then(scalar))
            .collect(),
    )
    .map(|origin| origin.parts)
    .unwrap_or_default();
    let fields: FxHashMap<_, _> = origin
        .fields
        .iter()
        .filter_map(|(key, value)| Some((key.clone(), composed_field(value)?)))
        .collect();
    (!parts.is_empty() || !fields.is_empty()).then_some(TextOrigin {
        literal: false,
        parts,
        fields,
    })
}

fn composed_field(origin: &TextOrigin) -> Option<TextOrigin> {
    if origin.literal {
        return None;
    }
    scalar(origin)
}
