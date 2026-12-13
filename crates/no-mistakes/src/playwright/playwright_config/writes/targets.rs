use super::{Expression, IdentifierReference, SymbolId, Writes};
use oxc_ast::ast::MemberExpression;

fn affects_selection(object: &Expression<'_>, key: &str) -> bool {
    // Replacing an array element or truncating a list changes its membership.
    if key == "length" || key.parse::<usize>().is_ok() {
        return object
            .get_inner_expression()
            .get_member_expr()
            .is_none_or(|member| {
                member
                    .static_property_name()
                    .and_then(|name| name.as_str())
                    .is_none_or(|name| matches!(name, "projects" | "testMatch" | "testIgnore"))
            });
    }
    matches!(
        key,
        "projects"
            | "name"
            | "testDir"
            | "testMatch"
            | "testIgnore"
            | "baseURL"
            | "testIdAttribute"
            | "use"
    )
}

impl Writes<'_, '_> {
    pub(super) fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }

    pub(super) fn relevant(&self, object: &Expression<'_>, key: &str) -> bool {
        if self.name_only {
            return key == "name" && object.get_inner_expression().get_member_expr().is_none();
        }
        affects_selection(object, key)
    }

    pub(super) fn root(&self, expression: &Expression<'_>) -> Option<SymbolId> {
        let mut value = expression.get_inner_expression();
        while let Some(member) = value.get_member_expr() {
            if member.static_property_name().and_then(|key| key.as_str()) == Some("reporter") {
                return None;
            }
            value = member.object().get_inner_expression();
        }
        let Expression::Identifier(id) = value else {
            return None;
        };
        self.symbol(id)
    }

    pub(super) fn record(&mut self, expression: &Expression<'_>) {
        if let Some(symbol) = self.root(expression) {
            self.symbols.insert(symbol);
        }
    }

    pub(super) fn member_write(&mut self, member: &MemberExpression<'_>) {
        let key = member.static_property_name().and_then(|key| key.as_str());
        if key.is_none_or(|key| self.relevant(member.object(), key)) {
            self.record(member.object());
        }
    }
}
