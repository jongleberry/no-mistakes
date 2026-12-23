//! One row of a closed domain, carrying plain string fields and any deferred
//! template fields that depend on imported string constants.
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::derived_arrays::StrPart;

#[derive(Clone, Default)]
pub(super) struct Row {
    pub(super) strings: FxHashMap<String, String>,
    pub(super) deferred: FxHashMap<String, Vec<StrPart>>,
    /// The truthiness of fields that hold a number, boolean, `null`, object or array.
    pub(super) flags: FxHashMap<String, bool>,
}

impl Row {
    pub(super) fn from_iter(iter: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            strings: iter.into_iter().collect(),
            deferred: FxHashMap::default(),
            flags: FxHashMap::default(),
        }
    }
    pub(super) fn get(&self, key: &str) -> Option<&String> {
        self.strings.get(key)
    }
    pub(super) fn contains_key(&self, key: &str) -> bool {
        self.strings.contains_key(key)
    }
    pub(super) fn has_field(&self, key: &str) -> bool {
        self.strings.contains_key(key) || self.deferred.contains_key(key)
    }
    pub(super) fn insert(&mut self, key: String, value: String) {
        self.strings.insert(key, value);
    }
    pub(super) fn remove(&mut self, key: &str) {
        self.strings.remove(key);
    }
    pub(super) fn len(&self) -> usize {
        self.strings.len()
    }
    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.strings.iter()
    }
    pub(super) fn deferred_parts(&self, key: &str) -> Option<Vec<StrPart>> {
        if let Some(parts) = self.deferred.get(key) {
            Some(parts.clone())
        } else {
            self.strings.get(key).map(|s| vec![StrPart::Lit(s.clone())])
        }
    }
}

impl std::ops::Index<&str> for Row {
    type Output = String;
    fn index(&self, key: &str) -> &Self::Output {
        &self.strings[key]
    }
}

#[derive(Clone)]
pub(super) struct Rows {
    pub(super) items: Vec<Row>,
    pub(super) count: usize,
    pub(super) opaque_fields: FxHashMap<String, String>,
    pub(super) array_name: Option<String>,
}

impl Rows {
    pub(super) fn plain(items: Vec<Row>, count: usize) -> Self {
        Self {
            items,
            count,
            opaque_fields: FxHashMap::default(),
            array_name: None,
        }
    }
    pub(super) fn with_meta(
        items: Vec<Row>,
        count: usize,
        opaque_fields: FxHashMap<String, String>,
        array_name: Option<String>,
    ) -> Self {
        Self {
            items,
            count,
            opaque_fields,
            array_name,
        }
    }
    pub(super) fn filtered(&self, items: Vec<Row>) -> Self {
        Self {
            count: items.len(),
            items,
            opaque_fields: self.opaque_fields.clone(),
            array_name: self.array_name.clone(),
        }
    }
}

// Dead code is analyzed as if executed. If every row was excluded, preserve
// the whole domain, including for imports joined after the walk.
pub(super) fn survivors<T>(items: &[T], keep: impl Fn(&T) -> bool) -> Vec<&T> {
    let selected: Vec<_> = items.iter().filter(|item| keep(item)).collect();
    if selected.is_empty() {
        items.iter().collect()
    } else {
        selected
    }
}

/// A non-string primitive literal (`number`, unary `+/-` `number`, `boolean`,
/// or `null`) that may sit on a closed-array record as unused metadata without
/// handing out a mutable reference.
pub(in crate::embedded::walk::closed_values::domains) fn is_primitive_metadata(
    expr: &oxc_ast::ast::Expression<'_>,
) -> bool {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::{Expression, UnaryOperator};
    match unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::NumericLiteral(_) => true,
        Expression::UnaryExpression(unary)
            if matches!(
                unary.operator,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
            ) =>
        {
            matches!(
                unwrap_ts_wrappers(&unary.argument),
                Expression::NumericLiteral(_)
            )
        }
        _ => false,
    }
}
