impl ImportCollector {
    /// Every function that `expr` can name, or `None` when no part of it is
    /// picked at run time.
    fn table_callee(&self, expr: &Expression<'_>) -> Option<ValueExpression> {
        let mut picked = false;
        let value = self.callee_arm(expr, &mut picked);
        picked.then_some(value)
    }

    fn callee_arm(&self, expr: &Expression<'_>, picked: &mut bool) -> ValueExpression {
        let either = |left: ValueExpression, right: ValueExpression| {
            ValueExpression::Either(std::sync::Arc::new(left), std::sync::Arc::new(right))
        };
        match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
            // The left side of `guard && table[key]` is never the function.
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_syntax::operator::LogicalOperator::And =>
            {
                self.callee_arm(&logical.right, picked)
            }
            Expression::LogicalExpression(logical) => either(
                self.callee_arm(&logical.left, picked),
                self.callee_arm(&logical.right, picked),
            ),
            Expression::ConditionalExpression(value) => either(
                self.callee_arm(&value.consequent, picked),
                self.callee_arm(&value.alternate, picked),
            ),
            Expression::AwaitExpression(awaited) => self.callee_arm(&awaited.argument, picked),
            Expression::Identifier(id) => {
                if let Some(value) = self.table_alias(id.name.as_str()) {
                    *picked = true;
                    return value.clone();
                }
                self.value_expression(expr)
            }
            Expression::ComputedMemberExpression(member) => self.picked_member(member, picked),
            Expression::StaticMemberExpression(member) if self.picks_object(&member.object) => {
                *picked = true;
                self.method_of(member)
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                oxc_ast::ast::ChainElement::ComputedMemberExpression(member) => {
                    self.picked_member(member, picked)
                }
                oxc_ast::ast::ChainElement::StaticMemberExpression(member)
                    if self.picks_object(&member.object) =>
                {
                    *picked = true;
                    self.method_of(member)
                }
                _ => ValueExpression::Unknown,
            },
            _ => self.value_expression(expr),
        }
    }

    fn table_alias(&self, name: &str) -> Option<&ValueExpression> {
        let scope = self.callee_binding_scope(name)?;
        self.table_calls.aliases.get(&(scope, name.to_string()))
    }

    fn picked_member(
        &self,
        member: &ComputedMemberExpression<'_>,
        picked: &mut bool,
    ) -> ValueExpression {
        // A built-in object cannot hold a configured sink.
        if self.names_builtin_object(&member.object) {
            return ValueExpression::Undefined;
        }
        let keys = self.literal_keys(&member.expression);
        *picked |= keys.as_ref().is_none_or(|keys| keys.len() > 1);
        self.member_value(&member.object, keys)
    }

    /// Known keys read as calls by name, so `el[on ? "add" : "remove"](x)` is
    /// judged like `el.add(x)` and `el.remove(x)`.
    fn member_value(&self, object: &Expression<'_>, keys: Option<Vec<String>>) -> ValueExpression {
        let table = std::sync::Arc::new(self.table_receiver(object));
        keys.and_then(|keys| {
            keys.into_iter()
                .map(|key| ValueExpression::Member(std::sync::Arc::clone(&table), key))
                .reduce(|left, right| {
                    ValueExpression::Either(std::sync::Arc::new(left), std::sync::Arc::new(right))
                })
        })
        .unwrap_or_else(|| ValueExpression::OpaqueMember(std::sync::Arc::clone(&table)))
    }

    fn method_of(&self, member: &StaticMemberExpression<'_>) -> ValueExpression {
        ValueExpression::Member(
            std::sync::Arc::new(self.table_receiver(&member.object)),
            member.property.name.to_string(),
        )
    }

    /// `stores[kind]` in `stores[kind].load(id)`: the key picks the object.
    fn picks_object(&self, object: &Expression<'_>) -> bool {
        match crate::syntax_helpers::unwrap_ts_wrappers(object) {
            Expression::Identifier(id) => self.table_alias(id.name.as_str()).is_some(),
            Expression::StaticMemberExpression(member) => self.picks_object(&member.object),
            Expression::ComputedMemberExpression(member) => {
                self.literal_keys(&member.expression)
                    .is_none_or(|keys| keys.len() > 1)
                    || self.picks_object(&member.object)
            }
            _ => false,
        }
    }

    fn table_receiver(&self, expr: &Expression<'_>) -> ValueExpression {
        match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => self
                .table_alias(id.name.as_str())
                .cloned()
                .unwrap_or_else(|| self.value_expression(expr)),
            Expression::StaticMemberExpression(member) => self.method_of(member),
            Expression::ComputedMemberExpression(member) => {
                self.member_value(&member.object, self.literal_keys(&member.expression))
            }
            _ => self.value_expression(expr),
        }
    }

    /// Every value a key can have, when they are all written in the code.
    fn literal_keys(&self, key: &Expression<'_>) -> Option<Vec<String>> {
        match crate::syntax_helpers::unwrap_ts_wrappers(key) {
            Expression::NumericLiteral(number) => Some(vec![number.value.to_string()]),
            Expression::ConditionalExpression(value) => {
                let mut keys = self.literal_keys(&value.consequent)?;
                keys.extend(self.literal_keys(&value.alternate)?);
                Some(keys)
            }
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                let scope = self.callee_binding_scope(name)?;
                self.table_calls
                    .keys
                    .get(&(scope, name.to_string()))
                    .cloned()
            }
            // `rows[Symbol.iterator]` always names the same method.
            Expression::StaticMemberExpression(member)
                if self.unbound_name(&member.object) == Some("Symbol") =>
            {
                Some(vec![format!("Symbol.{}", member.property.name)])
            }
            literal => static_import_specifier(literal).map(|key| vec![key]),
        }
    }

    fn names_builtin_object(&self, object: &Expression<'_>) -> bool {
        self.unbound_name(object).is_some_and(|name| {
            matches!(
                name,
                "console"
                    | "Math"
                    | "JSON"
                    | "Object"
                    | "Array"
                    | "String"
                    | "Number"
                    | "Date"
                    | "Reflect"
                    | "Intl"
            )
        })
    }

    fn unbound_name<'a>(&self, expr: &'a Expression<'_>) -> Option<&'a str> {
        let Expression::Identifier(id) = crate::syntax_helpers::unwrap_ts_wrappers(expr) else {
            return None;
        };
        let name = id.name.as_str();
        (self.callee_binding_scope(name).is_none()
            && !self.imported_bindings.contains(name)
            && !self.predeclared_imported_bindings.contains(name))
        .then_some(name)
    }
}
