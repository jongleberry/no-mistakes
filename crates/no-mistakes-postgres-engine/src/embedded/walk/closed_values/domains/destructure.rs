use super::{
    cooked_property_key_name, unwrap_ts_wrappers, BindingPattern, Domain, Expression, ScopeVisitor,
    VariableDeclarator,
};
use oxc_ast::ast::ObjectPattern;

impl ScopeVisitor<'_> {
    /// Why an array is not a closed set, naming the callback that broke it.
    pub(super) fn unclosed(&self, array: &str) -> String {
        match self.domains().reasons.get(array) {
            Some(why) => format!("{array} is not a closed set: {why}"),
            None => {
                format!("{array} is not a resolved, unchanged module-level const array of literals")
            }
        }
    }
    pub(super) fn bind_row_pattern(&mut self, pattern: &BindingPattern<'_>, domain: Domain) {
        match pattern {
            BindingPattern::BindingIdentifier(b) => self.domain_bind(b.name.as_str(), domain),
            BindingPattern::ObjectPattern(p) => self.bind_pattern_fields(p, &domain),
            _ => {}
        }
    }

    /// Each plain `{ field }` binding reads one field of every member.
    pub(super) fn bind_pattern_fields(&mut self, pattern: &ObjectPattern<'_>, domain: &Domain) {
        for prop in &pattern.properties {
            if prop.key.is_computed() {
                continue;
            }
            if let (Some(field), BindingPattern::BindingIdentifier(binding)) =
                (cooked_property_key_name(&prop.key), &prop.value)
            {
                self.domain_bind(
                    binding.name.as_str(),
                    Domain {
                        field: Some(field.to_string()),
                        ..domain.clone()
                    },
                );
            }
        }
    }

    /// `const { table, column } = config`, where `config` is a bound member.
    pub(in crate::embedded::walk) fn bind_domain_destructure(
        &mut self,
        d: &VariableDeclarator<'_>,
    ) {
        let BindingPattern::ObjectPattern(pattern) = &d.id else {
            return;
        };
        if let Some(Expression::CallExpression(call)) = d.init.as_ref().map(unwrap_ts_wrappers) {
            self.bind_lookup(pattern, call);
            return;
        }
        let Some(Expression::Identifier(source)) = d.init.as_ref().map(unwrap_ts_wrappers) else {
            return;
        };
        if !self.declaring_const || pattern.rest.is_some() {
            return;
        }
        let name = source.name.as_str();
        let Some(domain) = self
            .domain_scope(name)
            .and_then(|scope| self.domains().frames.get(scope)?.get(name))
            .cloned()
        else {
            return;
        };
        if domain.field.is_none() && (domain.after..domain.until).contains(&source.span.start) {
            self.bind_pattern_fields(pattern, &domain);
        }
    }
}

pub(super) fn binding_fields<'a>(
    pattern: &'a BindingPattern<'_>,
) -> Vec<(&'a str, Option<String>)> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => vec![(id.name.as_str(), None)],
        BindingPattern::ObjectPattern(object) => object
            .properties
            .iter()
            .filter_map(|prop| match &prop.value {
                BindingPattern::BindingIdentifier(id) => Some((
                    id.name.as_str(),
                    (!prop.key.is_computed())
                        .then(|| cooked_property_key_name(&prop.key).map(Into::into))
                        .flatten(),
                )),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

pub(super) fn binding_names<'a>(pattern: &'a BindingPattern<'_>) -> Vec<&'a str> {
    binding_fields(pattern)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

pub(super) fn failure(pattern: &BindingPattern<'_>, name: &str, reason: &str) -> String {
    match pattern {
        BindingPattern::ObjectPattern(_) => format!("cannot resolve {name} because {reason}"),
        _ => reason.to_owned(),
    }
}
